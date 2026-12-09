use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use chrono::Utc;
use uuid::Uuid;

use crate::{
    application_contract::{EnvironmentKind, EnvironmentState},
    core::{Environment, Project},
    persistence::Database,
};

pub fn create_managed(
    db: &Database,
    app_data_root: &Path,
    project: &Project,
    name: &str,
) -> Result<Environment, String> {
    validate_managed_name(name)?;
    if project.workspace_kind != "git" {
        return Err("Managed worktrees require a Git project.".to_string());
    }
    let primary_root = Path::new(&project.workspace_path);
    let filters = crate::git_command::RepositoryFilters::for_managed_worktree(primary_root)
        .map_err(|error| format!("Cannot create a managed worktree: {error}"))?;
    let status = git_output(filters.run(
        primary_root,
        &["status", "--porcelain=v1", "--untracked-files=all"],
    ))?;
    if !status.trim().is_empty() {
        return Err(
            "Commit, stash, or remove all tracked and untracked changes before creating a managed worktree."
                .to_string(),
        );
    }
    let base_commit = git(primary_root, &["rev-parse", "--verify", "HEAD"])?
        .trim()
        .to_string();
    if !matches!(base_commit.len(), 40 | 64)
        || !base_commit.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("The primary checkout does not have a valid HEAD commit.".to_string());
    }
    let environment_id = Uuid::new_v4().to_string();
    let short_id = environment_id.chars().take(8).collect::<String>();
    let branch = format!("cnerd/{}-{short_id}", slug(name));
    git(primary_root, &["check-ref-format", "--branch", &branch])?;
    if !git(primary_root, &["branch", "--list", &branch])?
        .trim()
        .is_empty()
    {
        return Err("The generated managed-worktree branch already exists.".to_string());
    }

    let app_data_root = fs::canonicalize(app_data_root)
        .map_err(|error| format!("Could not verify CNERD application data: {error}"))?;
    let managed_root = app_data_root.join("worktrees");
    fs::create_dir_all(&managed_root)
        .map_err(|error| format!("Could not create the managed-worktree folder: {error}"))?;
    let managed_root = fs::canonicalize(&managed_root)
        .map_err(|error| format!("Could not verify the managed-worktree folder: {error}"))?;
    if !managed_root.starts_with(&app_data_root) {
        return Err("The managed-worktree folder escaped CNERD application data.".to_string());
    }
    let primary_root_canonical = fs::canonicalize(primary_root)
        .map_err(|error| format!("Could not verify the primary checkout: {error}"))?;
    if managed_root.starts_with(&primary_root_canonical) {
        return Err(
            "CNERD application data is inside the primary repository, so a managed worktree cannot be created safely."
                .to_string(),
        );
    }
    let parent = managed_root.join(&environment_id);
    if parent.exists() {
        return Err("The managed-worktree destination already exists.".to_string());
    }
    let timestamp = Utc::now().to_rfc3339();
    let environment = Environment {
        id: environment_id,
        project_id: project.id.clone(),
        name: name.trim().to_string(),
        kind: EnvironmentKind::ManagedWorktree,
        workspace_path: dunce::simplified(&parent).to_string_lossy().to_string(),
        base_commit: Some(base_commit.clone()),
        branch: Some(branch.clone()),
        state: EnvironmentState::Creating,
        created_at: timestamp.clone(),
        updated_at: timestamp,
        archived_at: None,
        removed_at: None,
        last_error: None,
    };
    db.insert_environment(&environment)?;

    let path_text = environment.workspace_path.clone();
    let result = git(
        primary_root,
        &["worktree", "add", "-b", &branch, &path_text, &base_commit],
    );
    if let Err(error) = result {
        let error = if error.ends_with("Create the worktree manually.") {
            error
        } else {
            format!("{error} Create the worktree manually.")
        };
        rollback_failed_create(primary_root, Path::new(&path_text), &branch, &base_commit);
        let _ = db.set_environment_state(&environment.id, EnvironmentState::Error, Some(&error));
        return Err(error);
    }

    let verification = (|| -> Result<(), String> {
        let current_primary_status = git(
            primary_root,
            &["status", "--porcelain=v1", "--untracked-files=all"],
        )?;
        if !current_primary_status.trim().is_empty() {
            return Err(
                "The primary checkout changed while the managed worktree was being created; the new worktree was rolled back."
                    .to_string(),
            );
        }
        let created_root = git(Path::new(&path_text), &["rev-parse", "--show-toplevel"])?;
        let created_root = fs::canonicalize(created_root.trim())
            .map_err(|error| format!("The managed worktree path could not be verified: {error}"))?;
        let expected_root = fs::canonicalize(&path_text)
            .map_err(|error| format!("The managed worktree path could not be verified: {error}"))?;
        if created_root != expected_root {
            return Err("Git registered the managed worktree at an unexpected path.".to_string());
        }
        let created_head = git(&expected_root, &["rev-parse", "--verify", "HEAD"])?;
        if created_head.trim() != base_commit {
            return Err("Git created the managed worktree at an unexpected commit.".to_string());
        }
        Ok(())
    })();
    if let Err(reason) = verification {
        rollback_failed_create(primary_root, Path::new(&path_text), &branch, &base_commit);
        let _ = db.set_environment_state(&environment.id, EnvironmentState::Error, Some(&reason));
        return Err(reason);
    }
    db.set_environment_state(&environment.id, EnvironmentState::Ready, None)
}

pub fn archive(db: &Database, environment_id: &str) -> Result<Environment, String> {
    let environment = db.get_environment(environment_id)?;
    if environment.kind == EnvironmentKind::Primary {
        return Err("The primary checkout cannot be archived.".to_string());
    }
    if environment.state == EnvironmentState::Removed {
        return Err("The managed worktree has already been removed.".to_string());
    }
    if db.environment_has_live_sessions(environment_id)? {
        return Err(
            "Close every live session using this environment before archiving it.".to_string(),
        );
    }
    db.set_environment_state(environment_id, EnvironmentState::Archived, None)
}

pub fn remove(
    db: &Database,
    app_data_root: &Path,
    project: &Project,
    environment_id: &str,
) -> Result<Environment, String> {
    let environment = db.get_environment(environment_id)?;
    if environment.project_id != project.id {
        return Err("Choose an environment from this project.".to_string());
    }
    if environment.kind == EnvironmentKind::Primary {
        return Err("The primary checkout cannot be removed.".to_string());
    }
    if environment.state == EnvironmentState::Removed {
        return Ok(environment);
    }
    let blockers = db.environment_blocking_references(environment_id)?;
    if !blockers.is_empty() {
        return Err(format!(
            "Remove references to this environment first: {}.",
            blockers.join(", ")
        ));
    }
    let worktree_path = Path::new(&environment.workspace_path);
    if !worktree_path.is_dir() {
        db.set_environment_state(
            environment_id,
            EnvironmentState::Missing,
            Some("The managed worktree folder is missing; reconcile it before removal."),
        )?;
        return Err("The managed worktree folder is missing; nothing was deleted.".to_string());
    }
    let app_data_root = fs::canonicalize(app_data_root)
        .map_err(|error| format!("Could not verify CNERD application data: {error}"))?;
    let managed_root = fs::canonicalize(app_data_root.join("worktrees"))
        .map_err(|error| format!("Could not verify CNERD's managed-worktree folder: {error}"))?;
    if !managed_root.starts_with(&app_data_root) {
        return Err(
            "CNERD's managed-worktree folder resolves outside application data; nothing was deleted."
                .to_string(),
        );
    }
    let canonical_worktree = fs::canonicalize(worktree_path)
        .map_err(|error| format!("Could not verify the managed worktree path: {error}"))?;
    if canonical_worktree.parent() != Some(managed_root.as_path())
        || canonical_worktree
            .file_name()
            .and_then(|name| name.to_str())
            != Some(environment_id)
    {
        return Err(
            "The environment path is not a CNERD-owned managed-worktree location; nothing was deleted."
                .to_string(),
        );
    }
    let registered = parse_worktree_list(&git(
        Path::new(&project.workspace_path),
        &["worktree", "list", "--porcelain"],
    )?);
    match registered.get(&normalized(worktree_path)) {
        None => {
            db.set_environment_state(
                environment_id,
                EnvironmentState::Missing,
                Some("Git no longer reports this managed worktree; nothing was deleted."),
            )?;
            return Err(
                "Git no longer reports this managed worktree; nothing was deleted.".to_string(),
            );
        }
        Some(registration) if registration.locked => {
            db.set_environment_state(
                environment_id,
                EnvironmentState::Locked,
                Some("Git reports this managed worktree as locked."),
            )?;
            return Err(
                "Unlock and reconcile this managed worktree before removing it.".to_string(),
            );
        }
        Some(_) => {}
    }
    let status = git(
        worktree_path,
        &["status", "--porcelain=v1", "--untracked-files=all"],
    )?;
    if !status.trim().is_empty() {
        return Err(
            "The managed worktree has tracked or untracked changes and will not be removed."
                .to_string(),
        );
    }
    git(
        Path::new(&project.workspace_path),
        &[
            "worktree",
            "remove",
            "--",
            &dunce::simplified(worktree_path).to_string_lossy(),
        ],
    )?;
    db.set_environment_state(environment_id, EnvironmentState::Removed, None)
}

pub fn reconcile(
    db: &Database,
    app_data_root: &Path,
    project: &Project,
) -> Result<Vec<Environment>, String> {
    let worktrees = if project.workspace_kind == "git" {
        parse_worktree_list(&git(
            Path::new(&project.workspace_path),
            &["worktree", "list", "--porcelain"],
        )?)
    } else {
        HashMap::new()
    };
    for environment in db.list_environments(&project.id)? {
        if environment.state == EnvironmentState::Removed {
            continue;
        }
        let path = normalized(&environment.workspace_path);
        let registered = worktrees.get(&path);
        let (next, reason) = reconcile_state(app_data_root, &environment, project, registered);
        if next != environment.state || reason.map(str::to_string) != environment.last_error {
            db.set_environment_state(&environment.id, next, reason)?;
        }
    }
    db.list_environments(&project.id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct WorktreeRegistration {
    locked: bool,
    head: Option<String>,
    branch: Option<String>,
}

fn reconcile_state(
    app_data_root: &Path,
    environment: &Environment,
    project: &Project,
    registered: Option<&WorktreeRegistration>,
) -> (EnvironmentState, Option<&'static str>) {
    if !Path::new(&environment.workspace_path).is_dir() {
        return (
            EnvironmentState::Missing,
            Some("The environment folder is missing."),
        );
    }
    if project.workspace_kind != "git" && environment.kind == EnvironmentKind::Primary {
        return (EnvironmentState::Ready, None);
    }
    let Some(registered) = registered else {
        return (
            EnvironmentState::Error,
            Some(
                "Git does not report this environment as a worktree. Reconcile the repository before launching it.",
            ),
        );
    };
    if registered.locked {
        return (
            EnvironmentState::Locked,
            Some("Git reports this managed worktree as locked. Unlock it in Git, then reconcile."),
        );
    }
    if environment.kind == EnvironmentKind::ManagedWorktree {
        if !is_owned_managed_path(app_data_root, environment) {
            return (
                EnvironmentState::Error,
                Some(
                    "The managed worktree is outside CNERD application data. Nothing will launch or be removed until it is repaired.",
                ),
            );
        }
        let expected_branch = environment
            .branch
            .as_deref()
            .map(|branch| format!("refs/heads/{branch}"));
        if expected_branch.as_deref() != registered.branch.as_deref() {
            return (
                EnvironmentState::Error,
                Some(
                    "Git reports a different branch for this managed worktree. Restore the recorded branch, then reconcile.",
                ),
            );
        }
        if environment.state == EnvironmentState::Creating
            && environment.base_commit.as_deref() != registered.head.as_deref()
        {
            return (
                EnvironmentState::Error,
                Some(
                    "Managed-worktree creation was interrupted at an unexpected commit. Inspect it manually before retrying.",
                ),
            );
        }
    }
    if environment.state == EnvironmentState::Archived {
        (EnvironmentState::Archived, None)
    } else {
        (EnvironmentState::Ready, None)
    }
}

fn is_owned_managed_path(app_data_root: &Path, environment: &Environment) -> bool {
    let Ok(app_data_root) = fs::canonicalize(app_data_root) else {
        return false;
    };
    let Ok(managed_root) = fs::canonicalize(app_data_root.join("worktrees")) else {
        return false;
    };
    if !managed_root.starts_with(&app_data_root) {
        return false;
    }
    let Ok(worktree) = fs::canonicalize(&environment.workspace_path) else {
        return false;
    };
    worktree.parent() == Some(managed_root.as_path())
        && worktree.file_name().and_then(|name| name.to_str()) == Some(environment.id.as_str())
}

fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    git_output(crate::git_command::run(root, args))
}

fn git_output(output: std::io::Result<std::process::Output>) -> Result<String, String> {
    let output = output.map_err(|error| format!("Git could not start: {error}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if detail.is_empty() {
            format!("Git exited with status {}.", output.status)
        } else {
            detail
        });
    }
    String::from_utf8(output.stdout).map_err(|_| "Git returned non-UTF-8 output.".to_string())
}

fn rollback_failed_create(root: &Path, path: &Path, branch: &str, base_commit: &str) {
    if path.exists() {
        let _ = git(
            root,
            &[
                "worktree",
                "remove",
                "--",
                &dunce::simplified(path).to_string_lossy(),
            ],
        );
    }
    let branch_head = git(root, &["rev-parse", "--verify", branch]).ok();
    let is_registered = git(root, &["worktree", "list", "--porcelain"])
        .ok()
        .is_some_and(|value| value.contains(branch));
    if !is_registered
        && branch_head
            .as_deref()
            .is_some_and(|value| value.trim() == base_commit)
    {
        let _ = git(root, &["branch", "-d", "--", branch]);
    }
}

fn validate_managed_name(name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err("Environment names must contain 1 to 80 characters.".to_string());
    }
    if name.chars().any(char::is_control) {
        return Err("Environment names cannot contain control characters.".to_string());
    }
    Ok(())
}

fn slug(value: &str) -> String {
    let mut result = String::new();
    let mut separator = false;
    for character in value.to_ascii_lowercase().chars() {
        if character.is_ascii_alphanumeric() {
            result.push(character);
            separator = false;
        } else if !separator && !result.is_empty() {
            result.push('-');
            separator = true;
        }
    }
    let value = result.trim_matches('-');
    if value.is_empty() {
        "worktree".to_string()
    } else {
        value.chars().take(40).collect()
    }
}

fn parse_worktree_list(output: &str) -> HashMap<PathBuf, WorktreeRegistration> {
    let mut result = HashMap::new();
    let mut current: Option<PathBuf> = None;
    let mut locked = false;
    let mut head = None;
    let mut branch = None;
    for line in output.lines().chain(std::iter::once("")) {
        if let Some(path) = line.strip_prefix("worktree ") {
            if let Some(previous) = current.take() {
                result.insert(
                    previous,
                    WorktreeRegistration {
                        locked,
                        head: head.take(),
                        branch: branch.take(),
                    },
                );
            }
            current = Some(normalized(path));
            locked = false;
            head = None;
            branch = None;
        } else if let Some(value) = line.strip_prefix("HEAD ") {
            head = Some(value.to_string());
        } else if let Some(value) = line.strip_prefix("branch ") {
            branch = Some(value.to_string());
        } else if line == "locked" || line.starts_with("locked ") {
            locked = true;
        } else if line.is_empty()
            && let Some(path) = current.take()
        {
            result.insert(
                path,
                WorktreeRegistration {
                    locked,
                    head: head.take(),
                    branch: branch.take(),
                },
            );
            locked = false;
        }
    }
    result
}

fn normalized(path: impl AsRef<Path>) -> PathBuf {
    fs::canonicalize(path.as_ref()).unwrap_or_else(|_| path.as_ref().to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::WorkspaceStatus;

    fn run_git(root: &Path, args: &[&str]) {
        let output = crate::git_command::command(root)
            .args(args)
            .output()
            .expect("start fixture git");
        assert!(
            output.status.success(),
            "git {:?}: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn fixture() -> (PathBuf, PathBuf, Database, Project) {
        let root = std::env::temp_dir().join(format!("cnerd-environment-{}", Uuid::new_v4()));
        let repository = root.join("primary");
        let data_root = root.join("application-data");
        fs::create_dir_all(&repository).expect("create fixture repository");
        fs::create_dir_all(&data_root).expect("create fixture data root");
        run_git(&repository, &["init", "-b", "main"]);
        run_git(&repository, &["config", "user.name", "CNERD Test"]);
        run_git(
            &repository,
            &["config", "user.email", "cnerd@example.invalid"],
        );
        fs::write(repository.join("README.md"), "fixture\n").expect("write fixture file");
        run_git(&repository, &["add", "README.md"]);
        run_git(&repository, &["commit", "-m", "fixture"]);
        let database = Database::open(&root.join("environment.sqlite3")).expect("open fixture db");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Environment fixture".to_string(),
                workspace_path: repository.to_string_lossy().to_string(),
                workspace_kind: "git".to_string(),
                branch: "main".to_string(),
                is_dirty: false,
            })
            .expect("create fixture project");
        (root, data_root, database, project)
    }

    #[test]
    fn parser_tracks_locked_worktrees() {
        let parsed = parse_worktree_list(
            "worktree /tmp/main\nHEAD abc\nbranch refs/heads/main\n\nworktree /tmp/locked\nHEAD def\nlocked reason\n\n",
        );
        assert_eq!(
            parsed.get(Path::new("/tmp/main")),
            Some(&WorktreeRegistration {
                locked: false,
                head: Some("abc".to_string()),
                branch: Some("refs/heads/main".to_string()),
            })
        );
        assert_eq!(
            parsed.get(Path::new("/tmp/locked")),
            Some(&WorktreeRegistration {
                locked: true,
                head: Some("def".to_string()),
                branch: None,
            })
        );
    }

    #[test]
    fn generated_slugs_are_safe_and_bounded() {
        assert_eq!(slug(" Release: Agent Center "), "release-agent-center");
        assert_eq!(slug("///"), "worktree");
        assert!(slug(&"a".repeat(100)).len() <= 40);
    }

    #[test]
    fn failed_create_rollback_removes_only_the_clean_created_worktree_and_branch() {
        let (root, data_root, database, project) = fixture();
        let environment = create_managed(&database, &data_root, &project, "Rollback fixture")
            .expect("create rollback fixture");
        let branch = environment.branch.as_deref().expect("managed branch");
        let base = environment.base_commit.as_deref().expect("base commit");
        rollback_failed_create(
            Path::new(&project.workspace_path),
            Path::new(&environment.workspace_path),
            branch,
            base,
        );
        assert!(!Path::new(&environment.workspace_path).exists());
        assert!(
            git(
                Path::new(&project.workspace_path),
                &["branch", "--list", branch],
            )
            .expect("list rollback branch")
            .trim()
            .is_empty()
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove rollback fixture");
    }

    #[cfg(unix)]
    #[test]
    fn managed_worktree_creation_skips_the_post_checkout_hook() {
        use std::os::unix::fs::PermissionsExt;

        let (root, data_root, database, project) = fixture();
        let primary = Path::new(&project.workspace_path);
        let hooks = primary.join(".git/hooks");
        run_git(
            primary,
            &[
                "config",
                "--local",
                "core.hooksPath",
                hooks.to_str().unwrap(),
            ],
        );
        let hook = hooks.join("post-checkout");
        fs::write(&hook, "#!/bin/sh\nexit 73\n").unwrap();
        fs::set_permissions(hook, fs::Permissions::from_mode(0o700)).unwrap();

        let created = create_managed(&database, &data_root, &project, "Skip hook").unwrap();
        assert_eq!(created.state, EnvironmentState::Ready);
        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn managed_worktrees_refuse_repository_filters_before_registration() {
        let (root, data_root, database, project) = fixture();
        let primary = Path::new(&project.workspace_path);
        run_git(
            primary,
            &["config", "--local", "filter.fixture.smudge", "false"],
        );
        let error = create_managed(&database, &data_root, &project, "Filtered").unwrap_err();
        assert!(error.contains("defines Git filters"));
        assert!(error.contains("Create the worktree manually"));
        assert!(!data_root.join("worktrees").exists());
        let destination = data_root.join("direct");
        assert!(
            crate::git_command::run(
                primary,
                &[
                    "worktree",
                    "add",
                    "-b",
                    "fixture",
                    destination.to_str().unwrap()
                ],
            )
            .unwrap_err()
            .to_string()
            .contains("Create the worktree manually")
        );
        assert!(!destination.exists());
        drop(database);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn managed_worktree_lifecycle_rejects_dirty_state_and_never_forces_removal() {
        let (root, data_root, database, project) = fixture();
        fs::write(
            Path::new(&project.workspace_path).join("untracked.txt"),
            "dirty",
        )
        .expect("write dirty primary file");
        assert!(
            create_managed(&database, &data_root, &project, "Unsafe; name").is_err(),
            "an untracked primary checkout must block creation"
        );
        fs::remove_file(Path::new(&project.workspace_path).join("untracked.txt"))
            .expect("clean primary fixture");

        let environment = create_managed(&database, &data_root, &project, "Feature; literal")
            .expect("create managed worktree");
        assert_eq!(environment.state, EnvironmentState::Ready);
        assert!(Path::new(&environment.workspace_path).is_dir());
        assert!(
            fs::canonicalize(&environment.workspace_path)
                .expect("canonical managed path")
                .starts_with(fs::canonicalize(data_root.join("worktrees")).expect("managed root"))
        );
        assert!(
            environment
                .branch
                .as_deref()
                .is_some_and(|branch| branch.starts_with("cnerd/feature-literal-"))
        );
        let mut relocated = environment.clone();
        relocated.workspace_path = project.workspace_path.clone();
        let registration = WorktreeRegistration {
            locked: false,
            head: relocated.base_commit.clone(),
            branch: relocated
                .branch
                .as_deref()
                .map(|branch| format!("refs/heads/{branch}")),
        };
        assert_eq!(
            reconcile_state(&data_root, &relocated, &project, Some(&registration)).0,
            EnvironmentState::Error,
            "a managed record outside CNERD application data must never become ready"
        );
        let mut interrupted = environment.clone();
        interrupted.state = EnvironmentState::Creating;
        let unexpected = WorktreeRegistration {
            head: Some("0".repeat(40)),
            ..registration
        };
        assert_eq!(
            reconcile_state(&data_root, &interrupted, &project, Some(&unexpected)).0,
            EnvironmentState::Error,
            "an interrupted create at an unexpected commit must require repair"
        );

        run_git(
            Path::new(&project.workspace_path),
            &[
                "worktree",
                "lock",
                "--reason",
                "fixture",
                &environment.workspace_path,
            ],
        );
        let locked = reconcile(&database, &data_root, &project)
            .expect("reconcile locked worktree")
            .into_iter()
            .find(|candidate| candidate.id == environment.id)
            .expect("locked environment");
        assert_eq!(locked.state, EnvironmentState::Locked);
        run_git(
            Path::new(&project.workspace_path),
            &["worktree", "unlock", &environment.workspace_path],
        );
        assert_eq!(
            reconcile(&database, &data_root, &project)
                .expect("reconcile unlocked worktree")
                .into_iter()
                .find(|candidate| candidate.id == environment.id)
                .expect("unlocked environment")
                .state,
            EnvironmentState::Ready
        );

        let temporarily_missing = root.join("temporarily-missing");
        fs::rename(&environment.workspace_path, &temporarily_missing)
            .expect("move worktree out of place");
        assert_eq!(
            reconcile(&database, &data_root, &project)
                .expect("reconcile missing worktree")
                .into_iter()
                .find(|candidate| candidate.id == environment.id)
                .expect("missing environment")
                .state,
            EnvironmentState::Missing
        );
        fs::rename(&temporarily_missing, &environment.workspace_path)
            .expect("restore worktree path");
        assert_eq!(
            reconcile(&database, &data_root, &project)
                .expect("reconcile restored worktree")
                .into_iter()
                .find(|candidate| candidate.id == environment.id)
                .expect("restored environment")
                .state,
            EnvironmentState::Ready
        );

        let archived = archive(&database, &environment.id).expect("archive managed worktree");
        assert_eq!(archived.state, EnvironmentState::Archived);
        fs::write(
            Path::new(&environment.workspace_path).join("untracked;literal.txt"),
            "dirty",
        )
        .expect("dirty managed worktree");
        assert!(
            remove(&database, &data_root, &project, &environment.id).is_err(),
            "dirty worktrees must never be removed"
        );
        assert!(Path::new(&environment.workspace_path).is_dir());
        fs::remove_file(Path::new(&environment.workspace_path).join("untracked;literal.txt"))
            .expect("clean managed worktree");

        let removed = remove(&database, &data_root, &project, &environment.id)
            .expect("remove clean worktree without force");
        assert_eq!(removed.state, EnvironmentState::Removed);
        assert!(!Path::new(&environment.workspace_path).exists());
        assert!(
            git(
                Path::new(&project.workspace_path),
                &[
                    "branch",
                    "--list",
                    environment.branch.as_deref().expect("branch")
                ],
            )
            .expect("list retained branch")
            .contains("cnerd/feature-literal-")
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove environment fixture");
    }
}
