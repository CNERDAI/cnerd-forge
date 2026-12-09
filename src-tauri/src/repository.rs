use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path},
    process::Output,
};

use crate::{
    core::{
        RepositoryChange, RepositoryDiff, RepositoryOperationResult, RepositoryPushSnapshot,
        RepositoryStatus,
    },
    git_command::RepositoryFilters,
};
use sha2::{Digest, Sha256};

const MAX_CHANGES: usize = 500;
const MAX_DIFF_BYTES: usize = 512 * 1024;
const MAX_UNTRACKED_LINE_COUNT_BYTES: u64 = 1024 * 1024;

#[derive(Default)]
struct ChangeState {
    staged: bool,
    unstaged: bool,
    untracked: bool,
    conflicted: bool,
    staged_code: Option<String>,
    unstaged_code: Option<String>,
    additions: u64,
    deletions: u64,
    binary: bool,
}

pub fn inspect(root: &Path, project_id: &str) -> Result<RepositoryStatus, String> {
    if git_text(root, &["rev-parse", "--show-toplevel"]).is_err() {
        return Ok(folder_status(project_id));
    }

    let symbolic_branch = git_optional_text(root, &["symbolic-ref", "--quiet", "--short", "HEAD"]);
    let detached = symbolic_branch.is_none();
    let branch = symbolic_branch
        .or_else(|| git_optional_text(root, &["rev-parse", "--short", "HEAD"]))
        .unwrap_or_else(|| "No commits".to_string());
    let upstream = git_optional_text(
        root,
        &[
            "rev-parse",
            "--abbrev-ref",
            "--symbolic-full-name",
            "@{upstream}",
        ],
    );
    let remote_name = upstream
        .as_deref()
        .and_then(|value| value.split_once('/'))
        .map(|(remote, _)| remote.to_string());
    let (ahead, behind) = upstream
        .as_ref()
        .and_then(|_| {
            git_optional_text(
                root,
                &["rev-list", "--left-right", "--count", "HEAD...@{upstream}"],
            )
        })
        .and_then(|value| parse_ahead_behind(&value))
        .unwrap_or((0, 0));

    let filters = RepositoryFilters::load(root).map_err(|error| error.to_string())?;
    let mut states = BTreeMap::<String, ChangeState>::new();
    collect_name_status(root, &filters, false, &mut states)?;
    collect_name_status(root, &filters, true, &mut states)?;
    collect_conflicts(root, &filters, &mut states)?;
    collect_untracked(root, &mut states)?;
    collect_numstat(root, &filters, false, &mut states)?;
    collect_numstat(root, &filters, true, &mut states)?;

    let changed_file_count = states.len();
    let staged_file_count = states.values().filter(|state| state.staged).count();
    let untracked_file_count = states.values().filter(|state| state.untracked).count();
    let conflicted_file_count = states.values().filter(|state| state.conflicted).count();
    let additions = states.values().map(|state| state.additions).sum();
    let deletions = states.values().map(|state| state.deletions).sum();
    let dirty = changed_file_count > 0;
    let truncated = changed_file_count > MAX_CHANGES;
    let changes = states
        .into_iter()
        .take(MAX_CHANGES)
        .map(|(path, state)| RepositoryChange {
            path,
            status: change_label(&state).to_string(),
            staged: state.staged,
            unstaged: state.unstaged,
            untracked: state.untracked,
            conflicted: state.conflicted,
            additions: state.additions,
            deletions: state.deletions,
            binary: state.binary,
        })
        .collect();
    let push_snapshot = upstream.as_deref().and_then(|upstream| {
        push_identity(root, &branch, upstream)
            .ok()
            .map(|(snapshot, _)| snapshot)
    });
    let has_upstream = upstream.is_some();
    let conflict_free = conflicted_file_count == 0;

    Ok(RepositoryStatus {
        project_id: project_id.to_string(),
        workspace_kind: "git".to_string(),
        branch,
        detached,
        dirty,
        changed_file_count,
        staged_file_count,
        untracked_file_count,
        conflicted_file_count,
        additions,
        deletions,
        upstream,
        remote_name,
        push_snapshot: push_snapshot.clone(),
        ahead,
        behind,
        can_commit: dirty && conflict_free && !detached && !truncated,
        can_pull: has_upstream && conflict_free && !dirty && !detached,
        can_push: push_snapshot.is_some() && conflict_free && !detached && ahead > 0 && behind == 0,
        changes,
        truncated,
    })
}

pub fn diff(root: &Path, project_id: &str, path: &str) -> Result<RepositoryDiff, String> {
    validate_relative_path(path)?;
    let status = inspect(root, project_id)?;
    let change = status
        .changes
        .iter()
        .find(|change| change.path == path)
        .ok_or_else(|| "That file is not in the current repository changes.".to_string())?;

    let (text, binary) = if change.untracked {
        untracked_diff(root, path)?
    } else {
        let output = run_git(
            root,
            &["diff", "--no-color", "--no-renames", "HEAD", "--", path],
        );
        match output {
            Ok(output) if output.status.success() => (
                String::from_utf8_lossy(&output.stdout).into_owned(),
                change.binary,
            ),
            _ => {
                let staged = git_bytes(
                    root,
                    &["diff", "--cached", "--no-color", "--no-renames", "--", path],
                )?;
                let unstaged =
                    git_bytes(root, &["diff", "--no-color", "--no-renames", "--", path])?;
                let mut combined = staged;
                combined.extend_from_slice(&unstaged);
                (
                    String::from_utf8_lossy(&combined).into_owned(),
                    change.binary,
                )
            }
        }
    };
    let (diff, truncated) = truncate_text(text, MAX_DIFF_BYTES);
    Ok(RepositoryDiff {
        path: path.to_string(),
        diff,
        binary,
        truncated,
    })
}

pub fn commit(
    root: &Path,
    project_id: &str,
    paths: &[String],
    message: &str,
) -> Result<RepositoryOperationResult, String> {
    let message = message.trim();
    if message.is_empty() {
        return Err("Enter a commit message.".to_string());
    }
    if message.chars().count() > 500 {
        return Err("Keep the commit message to 500 characters or fewer.".to_string());
    }
    if paths.is_empty() {
        return Err("Select at least one changed file to commit.".to_string());
    }

    let selected = validated_path_set(paths)?;
    let before = inspect(root, project_id)?;
    require_git(&before)?;
    if before.truncated {
        return Err(
            "This repository has more changed files than CNERD can safely review at once. Use the terminal for this commit."
                .to_string(),
        );
    }
    if before.conflicted_file_count > 0 {
        return Err("Resolve repository conflicts before committing.".to_string());
    }
    let available = before
        .changes
        .iter()
        .map(|change| change.path.as_str())
        .collect::<BTreeSet<_>>();
    if let Some(path) = selected
        .iter()
        .find(|path| !available.contains(path.as_str()))
    {
        return Err(format!(
            "{path} is no longer in the current repository changes."
        ));
    }
    if let Some(change) = before
        .changes
        .iter()
        .find(|change| change.staged && !selected.contains(&change.path))
    {
        return Err(format!(
            "{} is already staged. Include every staged file in this commit or adjust it in the terminal first.",
            change.path
        ));
    }

    let mut add_args = vec!["add".to_string(), "--all".to_string(), "--".to_string()];
    add_args.extend(selected.iter().cloned());
    git_owned_text(root, &add_args)?;

    let staged = inspect(root, project_id)?;
    if let Some(change) = staged
        .changes
        .iter()
        .find(|change| change.staged && !selected.contains(&change.path))
    {
        return Err(format!(
            "{} became staged while preparing the commit. Review the repository before trying again.",
            change.path
        ));
    }
    if !staged.changes.iter().any(|change| change.staged) {
        return Err("The selected files do not contain anything Git can commit.".to_string());
    }

    git_owned_text(
        root,
        &["commit".to_string(), "-m".to_string(), message.to_string()],
    )?;
    let status = inspect(root, project_id)?;
    Ok(RepositoryOperationResult {
        summary: format!(
            "Committed {} {}.",
            selected.len(),
            if selected.len() == 1 { "file" } else { "files" }
        ),
        status,
    })
}

pub fn pull(
    root: &Path,
    project_id: &str,
    expected_branch: &str,
    expected_upstream: &str,
) -> Result<RepositoryOperationResult, String> {
    let before = inspect(root, project_id)?;
    require_git(&before)?;
    require_expected_repository(&before, expected_branch, expected_upstream)?;
    if before.dirty {
        return Err("Commit or otherwise clear local changes before pulling.".to_string());
    }
    if before.conflicted_file_count > 0 {
        return Err("Resolve repository conflicts before pulling.".to_string());
    }
    let (remote, remote_branch) = split_upstream(expected_upstream)?;
    git_text(
        root,
        &[
            "pull",
            "--ff-only",
            "--no-stat",
            "--",
            remote,
            remote_branch,
        ],
    )?;
    let status = inspect(root, project_id)?;
    Ok(RepositoryOperationResult {
        summary: format!("Pulled the latest commits from {expected_upstream}."),
        status,
    })
}

pub fn push(
    root: &Path,
    project_id: &str,
    expected_branch: &str,
    expected_upstream: &str,
    expected_ahead: u64,
    expected_snapshot: &RepositoryPushSnapshot,
) -> Result<RepositoryOperationResult, String> {
    let before = inspect(root, project_id)?;
    require_git(&before)?;
    require_expected_repository(&before, expected_branch, expected_upstream)?;
    if before.ahead != expected_ahead || expected_ahead == 0 {
        return Err(
            "The commits ready to push changed after confirmation. Refresh and review again."
                .to_string(),
        );
    }
    if before.behind > 0 {
        return Err(
            "The remote branch has newer commits. Pull and review before pushing.".to_string(),
        );
    }
    if before.conflicted_file_count > 0 {
        return Err("Resolve repository conflicts before pushing.".to_string());
    }

    let (approved, destination) = push_identity(root, expected_branch, expected_upstream)?;
    if &approved != expected_snapshot {
        return Err(
            "The approved commit, destination or upstream changed. Refresh and review again."
                .into(),
        );
    }
    let refspec = format!("{}:{}", approved.head_oid, approved.destination_ref);
    git_owned_text(
        root,
        &[
            "push".to_string(),
            "--porcelain".to_string(),
            "--".to_string(),
            destination,
            refspec,
        ],
    )?;
    let tracking_updated = git_text(
        root,
        &[
            "update-ref",
            &approved.upstream_ref,
            &approved.head_oid,
            &approved.upstream_oid,
        ],
    )
    .is_ok();
    let status = inspect(root, project_id)?;
    Ok(RepositoryOperationResult {
        summary: format!(
            "Pushed {expected_ahead} {} to {expected_upstream}.{}",
            if expected_ahead == 1 {
                "commit"
            } else {
                "commits"
            },
            if tracking_updated {
                ""
            } else {
                " Local tracking changed concurrently; refresh it before another push."
            }
        ),
        status,
    })
}

fn push_identity(
    root: &Path,
    branch: &str,
    upstream: &str,
) -> Result<(RepositoryPushSnapshot, String), String> {
    let (remote, remote_branch) = split_upstream(upstream)?;
    let destination = git_text(root, &["remote", "get-url", "--push", "--all", remote])?;
    if destination.lines().count() != 1 || destination.is_empty() {
        return Err("Push requires exactly one configured destination.".into());
    }
    let snapshot = RepositoryPushSnapshot {
        branch: branch.into(),
        upstream: upstream.into(),
        head_oid: git_text(root, &["rev-parse", "--verify", "HEAD^{commit}"])?,
        upstream_oid: git_text(root, &["rev-parse", "--verify", "@{upstream}^{commit}"])?,
        upstream_ref: git_text(root, &["rev-parse", "--symbolic-full-name", "@{upstream}"])?,
        remote_name: remote.into(),
        remote_identity: format!("{:x}", Sha256::digest(destination.as_bytes())),
        destination_ref: format!("refs/heads/{remote_branch}"),
    };
    if !snapshot.upstream_ref.starts_with("refs/remotes/") {
        return Err("Push requires a remote tracking reference.".into());
    }
    Ok((snapshot, destination))
}

fn collect_name_status(
    root: &Path,
    filters: &RepositoryFilters,
    staged: bool,
    states: &mut BTreeMap<String, ChangeState>,
) -> Result<(), String> {
    let args = if staged {
        vec!["diff", "--cached", "--no-renames", "--name-status", "-z"]
    } else {
        vec!["diff", "--no-renames", "--name-status", "-z"]
    };
    let bytes = output_bytes(filters.run(root, &args))?;
    let parts = bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    for pair in parts.chunks(2) {
        if pair.len() != 2 {
            return Err("Git returned an unexpected changed-file list.".to_string());
        }
        let code = String::from_utf8_lossy(pair[0]).into_owned();
        let path = String::from_utf8_lossy(pair[1]).into_owned();
        let state = states.entry(path).or_default();
        if staged {
            state.staged = true;
            state.staged_code = Some(code);
        } else {
            state.unstaged = true;
            state.unstaged_code = Some(code);
        }
    }
    Ok(())
}

fn collect_numstat(
    root: &Path,
    filters: &RepositoryFilters,
    staged: bool,
    states: &mut BTreeMap<String, ChangeState>,
) -> Result<(), String> {
    let args = if staged {
        vec!["diff", "--cached", "--no-renames", "--numstat", "-z"]
    } else {
        vec!["diff", "--no-renames", "--numstat", "-z"]
    };
    let bytes = output_bytes(filters.run(root, &args))?;
    for record in bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
    {
        let fields = record.splitn(3, |byte| *byte == b'\t').collect::<Vec<_>>();
        if fields.len() != 3 {
            return Err("Git returned unexpected line-change totals.".to_string());
        }
        let path = String::from_utf8_lossy(fields[2]).into_owned();
        let state = states.entry(path).or_default();
        if fields[0] == b"-" || fields[1] == b"-" {
            state.binary = true;
            continue;
        }
        state.additions += String::from_utf8_lossy(fields[0])
            .parse::<u64>()
            .unwrap_or(0);
        state.deletions += String::from_utf8_lossy(fields[1])
            .parse::<u64>()
            .unwrap_or(0);
    }
    Ok(())
}

fn collect_conflicts(
    root: &Path,
    filters: &RepositoryFilters,
    states: &mut BTreeMap<String, ChangeState>,
) -> Result<(), String> {
    let bytes = output_bytes(filters.run(root, &["diff", "--name-only", "--diff-filter=U", "-z"]))?;
    for path in bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
    {
        let path = String::from_utf8_lossy(path).into_owned();
        let state = states.entry(path).or_default();
        state.conflicted = true;
        state.staged = true;
        state.unstaged = true;
    }
    Ok(())
}

fn collect_untracked(
    root: &Path,
    states: &mut BTreeMap<String, ChangeState>,
) -> Result<(), String> {
    let bytes = git_bytes(root, &["ls-files", "--others", "--exclude-standard", "-z"])?;
    for path in bytes
        .split(|byte| *byte == 0)
        .filter(|part| !part.is_empty())
    {
        let path = String::from_utf8_lossy(path).into_owned();
        let state = states.entry(path.clone()).or_default();
        state.untracked = true;
        state.unstaged = true;
        let absolute = root.join(&path);
        let Ok(metadata) = fs::symlink_metadata(&absolute) else {
            continue;
        };
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            state.binary = true;
            continue;
        }
        if metadata.len() > MAX_UNTRACKED_LINE_COUNT_BYTES {
            continue;
        }
        let Ok(contents) = fs::read(&absolute) else {
            continue;
        };
        if contents.contains(&0) {
            state.binary = true;
        } else {
            state.additions = line_count(&contents);
        }
    }
    Ok(())
}

fn untracked_diff(root: &Path, path: &str) -> Result<(String, bool), String> {
    let absolute = root.join(path);
    let metadata = fs::symlink_metadata(&absolute)
        .map_err(|_| "The selected untracked file is no longer available.".to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Ok((
            "Untracked binary or linked file; text preview is unavailable.\n".to_string(),
            true,
        ));
    }
    if metadata.len() > MAX_DIFF_BYTES as u64 {
        return Ok((
            "Untracked file is too large for an inline preview.\n".to_string(),
            false,
        ));
    }
    let contents = fs::read(&absolute)
        .map_err(|error| format!("Could not read the untracked file: {error}"))?;
    if contents.contains(&0) {
        return Ok((
            "Untracked binary file; text preview is unavailable.\n".to_string(),
            true,
        ));
    }
    let body = String::from_utf8_lossy(&contents)
        .lines()
        .map(|line| format!("+{line}"))
        .collect::<Vec<_>>()
        .join("\n");
    Ok((format!("--- /dev/null\n+++ b/{path}\n{body}\n"), false))
}

fn change_label(state: &ChangeState) -> &'static str {
    if state.conflicted {
        return "Conflicted";
    }
    if state.untracked {
        return "Untracked";
    }
    let code = state
        .unstaged_code
        .as_deref()
        .or(state.staged_code.as_deref())
        .unwrap_or("M");
    match code.chars().next().unwrap_or('M') {
        'A' => "Added",
        'D' => "Deleted",
        'T' => "Type changed",
        _ => "Modified",
    }
}

fn folder_status(project_id: &str) -> RepositoryStatus {
    RepositoryStatus {
        project_id: project_id.to_string(),
        workspace_kind: "folder".to_string(),
        branch: String::new(),
        detached: false,
        dirty: false,
        changed_file_count: 0,
        staged_file_count: 0,
        untracked_file_count: 0,
        conflicted_file_count: 0,
        additions: 0,
        deletions: 0,
        upstream: None,
        remote_name: None,
        push_snapshot: None,
        ahead: 0,
        behind: 0,
        can_commit: false,
        can_pull: false,
        can_push: false,
        changes: Vec::new(),
        truncated: false,
    }
}

fn require_git(status: &RepositoryStatus) -> Result<(), String> {
    if status.workspace_kind == "git" {
        Ok(())
    } else {
        Err("This project folder is not a Git repository.".to_string())
    }
}

fn require_expected_repository(
    status: &RepositoryStatus,
    expected_branch: &str,
    expected_upstream: &str,
) -> Result<(), String> {
    if status.detached || status.branch != expected_branch {
        return Err("The active Git branch changed. Refresh and review again.".to_string());
    }
    if status.upstream.as_deref() != Some(expected_upstream) {
        return Err("The upstream Git branch changed. Refresh and review again.".to_string());
    }
    Ok(())
}

fn split_upstream(upstream: &str) -> Result<(&str, &str), String> {
    let (remote, branch) = upstream
        .split_once('/')
        .ok_or_else(|| "The configured upstream branch is not valid.".to_string())?;
    if remote.is_empty() || branch.is_empty() || remote.starts_with('-') || branch.starts_with('-')
    {
        return Err("The configured upstream branch is not safe to use.".to_string());
    }
    Ok((remote, branch))
}

fn validated_path_set(paths: &[String]) -> Result<BTreeSet<String>, String> {
    let mut selected = BTreeSet::new();
    for path in paths {
        validate_relative_path(path)?;
        selected.insert(path.clone());
    }
    Ok(selected)
}

fn validate_relative_path(path: &str) -> Result<(), String> {
    let candidate = Path::new(path);
    if path.is_empty()
        || candidate.is_absolute()
        || candidate
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("Repository file paths must stay inside the project.".to_string());
    }
    Ok(())
}

fn parse_ahead_behind(value: &str) -> Option<(u64, u64)> {
    let mut parts = value.split_whitespace();
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

fn line_count(contents: &[u8]) -> u64 {
    if contents.is_empty() {
        return 0;
    }
    contents.iter().filter(|byte| **byte == b'\n').count() as u64
        + u64::from(contents.last() != Some(&b'\n'))
}

fn truncate_text(text: String, maximum_bytes: usize) -> (String, bool) {
    if text.len() <= maximum_bytes {
        return (text, false);
    }
    let mut boundary = maximum_bytes;
    while boundary > 0 && !text.is_char_boundary(boundary) {
        boundary -= 1;
    }
    let mut truncated = text[..boundary].to_string();
    truncated.push_str("\n… diff truncated …\n");
    (truncated, true)
}

fn git_optional_text(root: &Path, args: &[&str]) -> Option<String> {
    git_text(root, args)
        .ok()
        .map(|value| value.trim().to_string())
}

fn git_text(root: &Path, args: &[&str]) -> Result<String, String> {
    let output = run_git(root, args)?;
    if output.status.success() {
        return String::from_utf8(output.stdout)
            .map(|value| value.trim().to_string())
            .map_err(|_| "Git returned text that was not valid UTF-8.".to_string());
    }
    Err(git_error(&output))
}

fn git_bytes(root: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    output_bytes(crate::git_command::run(root, args))
}

fn output_bytes(output: std::io::Result<Output>) -> Result<Vec<u8>, String> {
    let output = output.map_err(|error| format!("Git could not be started: {error}"))?;
    if output.status.success() {
        Ok(output.stdout)
    } else {
        Err(git_error(&output))
    }
}

fn git_owned_text(root: &Path, args: &[String]) -> Result<String, String> {
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();
    let output = run_git(root, &args)?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        Err(git_error(&output))
    }
}

fn run_git(root: &Path, args: &[&str]) -> Result<Output, String> {
    crate::git_command::run(root, args)
        .map_err(|error| format!("Git could not be started: {error}"))
}

fn git_error(output: &Output) -> String {
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if stderr.is_empty() {
        "Git could not complete the repository operation.".to_string()
    } else {
        stderr
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::{commit, inspect, pull, push};

    #[cfg(unix)]
    #[test]
    fn commit_runs_pre_commit_and_commit_message_hooks() {
        use std::os::unix::fs::PermissionsExt;

        let root = repository();
        git(
            &root,
            &["config", "--local", "core.hooksPath", ".git/hooks"],
        );
        for name in ["pre-commit", "commit-msg"] {
            let hook = root.join(".git/hooks").join(name);
            fs::write(&hook, format!("#!/bin/sh\ntouch .git/{name}-ran\n")).unwrap();
            fs::set_permissions(hook, fs::Permissions::from_mode(0o700)).unwrap();
        }
        fs::write(root.join("tracked.txt"), "modified fixture\n").unwrap();
        commit(&root, "project", &["tracked.txt".into()], "test hooks").unwrap();
        for name in ["pre-commit", "commit-msg"] {
            assert!(root.join(format!(".git/{name}-ran")).is_file());
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn push_rejects_changed_head_remote_and_upstream_snapshot() {
        let root = repository();
        let remote = std::env::temp_dir().join(format!("cnerd-m6-{}.git", uuid::Uuid::new_v4()));
        fs::create_dir(&remote).unwrap();
        git(&remote, &["init", "--bare"]);
        git(
            &root,
            &["remote", "add", "origin", remote.to_str().unwrap()],
        );
        git(&root, &["push", "-u", "origin", "main"]);
        fs::write(root.join("tracked.txt"), "approved\n").unwrap();
        git(&root, &["add", "tracked.txt"]);
        git(&root, &["commit", "-m", "approved"]);
        let approved = inspect(&root, "project").unwrap().push_snapshot.unwrap();
        git(&root, &["commit", "--amend", "-m", "changed commit"]);
        assert_eq!(inspect(&root, "project").unwrap().ahead, 1);
        assert!(
            push(&root, "project", "main", "origin/main", 1, &approved)
                .unwrap_err()
                .contains("approved commit")
        );
        let current = inspect(&root, "project").unwrap().push_snapshot.unwrap();
        git(
            &root,
            &[
                "remote",
                "set-url",
                "--push",
                "origin",
                "/tmp/cnerd-m6-other-remote",
            ],
        );
        assert!(push(&root, "project", "main", "origin/main", 1, &current).is_err());
        git(
            &root,
            &[
                "remote",
                "set-url",
                "--push",
                "origin",
                remote.to_str().unwrap(),
            ],
        );
        let mut changed = current.clone();
        changed.upstream_oid = "0".repeat(40);
        assert!(push(&root, "project", "main", "origin/main", 1, &changed).is_err());
        changed = current.clone();
        changed.destination_ref = "refs/heads/other".into();
        assert!(push(&root, "project", "main", "origin/main", 1, &changed).is_err());
        let actual = super::git_text(&remote, &["rev-parse", "refs/heads/main"]).unwrap();
        assert_eq!(actual, current.upstream_oid);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            git(
                &root,
                &["config", "--local", "core.hooksPath", ".git/hooks"],
            );
            let hook = root.join(".git/hooks/pre-push");
            fs::write(&hook, "#!/bin/sh\ntouch .git/pre-push-ran\n").unwrap();
            fs::set_permissions(hook, fs::Permissions::from_mode(0o700)).unwrap();
        }
        push(&root, "project", "main", "origin/main", 1, &current).unwrap();
        #[cfg(unix)]
        assert!(root.join(".git/pre-push-ran").is_file());
        assert_eq!(
            super::git_text(&remote, &["rev-parse", "refs/heads/main"]).unwrap(),
            current.head_oid
        );
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(remote).unwrap();
    }

    #[test]
    fn diff_ignores_configured_text_conversion() {
        let root = repository();
        fs::write(root.join(".gitattributes"), "tracked.txt diff=fixture\n").unwrap();
        git(&root, &["config", "diff.fixture.textconv", "false"]);
        fs::write(root.join("tracked.txt"), "updated content\n").unwrap();
        let result = super::diff(&root, "project", "tracked.txt").expect("inspect raw diff");
        assert!(result.diff.contains("+updated content"));
        fs::remove_dir_all(root).unwrap();
    }

    fn git(root: &Path, args: &[&str]) {
        let output = crate::git_command::command(root)
            .args(args)
            .output()
            .expect("run git fixture command");
        assert!(
            output.status.success(),
            "git {:?}: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn repository() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("cnerd-repository-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create repository fixture");
        git(&root, &["init", "-b", "main"]);
        git(&root, &["config", "user.email", "tests@cnerd.local"]);
        git(&root, &["config", "user.name", "CNERD Tests"]);
        fs::write(root.join("tracked.txt"), "one\n").expect("write tracked fixture");
        git(&root, &["add", "tracked.txt"]);
        git(&root, &["commit", "-m", "Initial"]);
        root
    }

    #[test]
    fn reports_tracked_and_untracked_line_changes() {
        let root = repository();
        fs::write(root.join("tracked.txt"), "two\n").expect("modify tracked fixture");
        fs::write(root.join("new.txt"), "alpha\nbeta\n").expect("write untracked fixture");

        let status = inspect(&root, "project").expect("inspect repository");
        assert_eq!(status.workspace_kind, "git");
        assert_eq!(status.branch, "main");
        assert_eq!(status.changed_file_count, 2);
        assert_eq!(status.untracked_file_count, 1);
        assert_eq!(status.additions, 3);
        assert_eq!(status.deletions, 1);
        assert!(status.can_commit);
        assert!(!status.can_push);

        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn commits_selected_files_and_preserves_unselected_changes() {
        let root = repository();
        fs::write(root.join("tracked.txt"), "two\n").expect("modify tracked fixture");
        fs::write(root.join("new.txt"), "new\n").expect("write untracked fixture");

        let result = commit(
            &root,
            "project",
            &["tracked.txt".to_string()],
            "Update tracked file",
        )
        .expect("commit selected change");
        assert_eq!(result.status.changed_file_count, 1);
        assert_eq!(result.status.changes[0].path, "new.txt");
        assert_eq!(result.status.changes[0].status, "Untracked");

        fs::remove_dir_all(root).expect("remove repository fixture");
    }

    #[test]
    fn pushes_confirmed_commits_and_fast_forward_pulls() {
        let root = repository();
        let remote =
            std::env::temp_dir().join(format!("cnerd-remote-{}.git", uuid::Uuid::new_v4()));
        fs::create_dir_all(&remote).expect("create remote fixture");
        git(&remote, &["init", "--bare", "-b", "main"]);
        git(
            &root,
            &[
                "remote",
                "add",
                "origin",
                remote.to_str().expect("utf8 remote"),
            ],
        );
        git(&root, &["push", "-u", "origin", "main"]);

        fs::write(root.join("tracked.txt"), "two\n").expect("modify tracked fixture");
        let committed = commit(
            &root,
            "project",
            &["tracked.txt".to_string()],
            "Local update",
        )
        .expect("commit local update");
        assert_eq!(committed.status.ahead, 1);
        let pushed = push(
            &root,
            "project",
            "main",
            "origin/main",
            1,
            committed.status.push_snapshot.as_ref().unwrap(),
        )
        .expect("push commit");
        assert_eq!(pushed.status.ahead, 0);

        let other = std::env::temp_dir().join(format!("cnerd-other-{}", uuid::Uuid::new_v4()));
        let clone = crate::git_command::command(&root)
            .args([
                "clone",
                remote.to_str().expect("utf8 remote"),
                other.to_str().expect("utf8 clone"),
            ])
            .output()
            .expect("clone remote fixture");
        assert!(
            clone.status.success(),
            "{}",
            String::from_utf8_lossy(&clone.stderr)
        );
        git(&other, &["config", "user.email", "tests@cnerd.local"]);
        git(&other, &["config", "user.name", "CNERD Tests"]);
        fs::write(other.join("remote.txt"), "remote\n").expect("write remote update");
        git(&other, &["add", "remote.txt"]);
        git(&other, &["commit", "-m", "Remote update"]);
        git(&other, &["push", "origin", "main"]);

        let pulled = pull(&root, "project", "main", "origin/main").expect("pull remote update");
        assert!(root.join("remote.txt").is_file());
        assert_eq!(pulled.status.behind, 0);

        fs::remove_dir_all(root).expect("remove repository fixture");
        fs::remove_dir_all(other).expect("remove clone fixture");
        fs::remove_dir_all(remote).expect("remove remote fixture");
    }
}
