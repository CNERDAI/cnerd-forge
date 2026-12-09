use std::{
    fs,
    path::{Component, Path, PathBuf},
};

use crate::application_contract::{
    ApprovalMode, EffectivePermissionPolicy, EscalationPolicy, SandboxLevel,
};

pub const MACHINE_CEILING_SETTING: &str = "machine_permission_ceiling";

pub fn effective_policy(
    requested: SandboxLevel,
    machine_ceiling: SandboxLevel,
    approval_mode: ApprovalMode,
    escalation_policy: EscalationPolicy,
) -> EffectivePermissionPolicy {
    let effective = requested.min(machine_ceiling);
    EffectivePermissionPolicy {
        requested,
        machine_ceiling,
        effective,
        approval_mode,
        escalation_policy,
        clamp_reason: (effective != requested).then(|| {
            "The machine permission ceiling reduced this session to read-only.".to_string()
        }),
    }
}

// The provider adapter must establish that these are the complete operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileChange<'a> {
    Add(&'a Path),
    Update(&'a Path),
    Move(&'a Path, &'a Path),
    Delete(&'a Path),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoSafeInspection<'a> {
    pub action_type: &'a str,
    pub effective_sandbox: SandboxLevel,
    pub requests_network_access: bool,
    pub requests_additional_filesystem_access: bool,
    pub workspace_path: &'a Path,
    pub cwd: &'a Path,
    pub file_changes: Option<&'a [FileChange<'a>]>,
    pub requests_session_grant: bool,
    pub command: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoSafeDecision {
    pub safe: bool,
    pub rule: &'static str,
    pub reason: String,
}

pub fn classify_auto_safe(input: &AutoSafeInspection<'_>) -> AutoSafeDecision {
    if input.action_type == "file_change" {
        let mut decision = inspect_action(input);
        let count = reported_path_count(input.file_changes);
        decision.reason.push_str(&match count {
            Some(count) => format!(" Reported paths: {count}."),
            None => " Reported paths: unknown.".to_string(),
        });
        decision
    } else {
        inspect_action(input)
    }
}

pub(crate) fn reported_path_count(changes: Option<&[FileChange<'_>]>) -> Option<usize> {
    changes.map(|changes| {
        changes
            .iter()
            .map(|change| usize::from(matches!(change, FileChange::Move(..))) + 1)
            .sum()
    })
}

fn inspect_action(input: &AutoSafeInspection<'_>) -> AutoSafeDecision {
    if input.requests_network_access {
        return denied(
            "network_access",
            "Network access and network-policy changes always require review.",
        );
    }
    if input.requests_additional_filesystem_access {
        return denied(
            "filesystem_expansion",
            "Additional filesystem permissions always require review.",
        );
    }
    match verified_within(input.workspace_path, input.cwd) {
        Ok(true) => {}
        Ok(false) => {
            return denied(
                "workspace_boundary",
                "The action is outside the selected environment.",
            );
        }
        Err(()) => return unverified_boundary(),
    }
    if input.action_type == "file_change" {
        return classify_file_changes(input);
    }
    if input.action_type != "command" {
        return denied(
            "unknown_action",
            "The action type is not eligible for automatic approval.",
        );
    }
    let Some(raw_command) = input
        .command
        .map(str::trim)
        .filter(|value| !value.is_empty())
    else {
        return denied("missing_command", "The command was not provided.");
    };
    let command = unwrap_login_shell(raw_command).unwrap_or(raw_command);
    let lowered = command.to_ascii_lowercase();
    if contains_shell_control(command) {
        return denied(
            "shell_control",
            "Shell composition and redirection require review.",
        );
    }
    if [
        "credential",
        "password",
        "passwd",
        "secret",
        "token",
        "keychain",
        "ssh",
        "curl",
        "wget",
        "scp",
        "rsync",
        "osascript",
        "powershell",
        "cmd.exe",
        "sudo",
        "rm ",
        "rmdir",
        "unlink",
        "chmod",
        "chown",
        "kill",
        "pkill",
        "open ",
        "xdg-open",
    ]
    .iter()
    .any(|term| lowered.contains(term))
    {
        return denied(
            "sensitive_or_external",
            "Credential, network, destructive, or external actions require review.",
        );
    }

    let words = command.split_whitespace().collect::<Vec<_>>();
    match references_external_path(input.workspace_path, input.cwd, &words[1..]) {
        Ok(true) => {
            return denied(
                "external_path",
                "A command argument references a path outside the selected environment.",
            );
        }
        Ok(false) => {}
        Err(()) => return unverified_boundary(),
    }
    denied("unknown_executable", "Commands require manual review.")
}

fn classify_file_changes(input: &AutoSafeInspection<'_>) -> AutoSafeDecision {
    if input.requests_session_grant {
        return denied(
            "session_grant",
            "A write grant for the rest of the session requires review.",
        );
    }
    if input.effective_sandbox == SandboxLevel::ReadOnly {
        return denied(
            "read_only_sandbox",
            "The effective read-only sandbox cannot automatically approve file changes.",
        );
    }
    let Some(changes) = input.file_changes.filter(|changes| !changes.is_empty()) else {
        return denied(
            "unknown_file_change_paths",
            "The complete set of changed paths could not be verified.",
        );
    };
    let Ok(workspace) = fs::canonicalize(input.workspace_path) else {
        return unverified_boundary();
    };
    for change in changes {
        let paths: &[&Path] = match change {
            FileChange::Add(path) | FileChange::Update(path) => &[*path],
            FileChange::Move(from, to) => &[*from, *to],
            FileChange::Delete(_) => {
                return denied("file_deletion", "File deletions require review.");
            }
        };
        for path in paths {
            if !path.is_absolute() {
                return denied(
                    "unknown_file_change_paths",
                    "The complete set of absolute changed paths could not be verified.",
                );
            }
            if let Err(decision) = verify_change_path(input.workspace_path, &workspace, path) {
                return decision;
            }
        }
    }
    allowed(
        "workspace_file_change",
        "All reported file changes passed the selected environment and sensitive path checks.",
    )
}

fn verify_change_path(
    raw_workspace: &Path,
    workspace: &Path,
    path: &Path,
) -> Result<(), AutoSafeDecision> {
    let workspace = dunce::simplified(workspace);
    let path = dunce::simplified(path);
    let raw_workspace = dunce::simplified(raw_workspace);
    let (raw_root, raw_relative) = match path.strip_prefix(raw_workspace) {
        Ok(relative) => (raw_workspace, relative),
        Err(_) => (
            workspace,
            path.strip_prefix(workspace)
                .map_err(|_| outside_change_root())?,
        ),
    };
    verify_change_names(raw_relative)?;

    let resolved = resolve_boundary_path(path).map_err(|_| unverified_boundary())?;
    let resolved = dunce::simplified(&resolved);
    let resolved_relative = resolved
        .strip_prefix(workspace)
        .ok()
        .filter(|relative| !relative.as_os_str().is_empty())
        .ok_or_else(outside_change_root)?;
    verify_change_names(resolved_relative)?;

    // Walk only parents represented inside the environment. Inspect the raw
    // path too, since canonicalization can hide links and protected names.
    for (candidate, root) in [(path, raw_root), (resolved, workspace)] {
        for ancestor in candidate
            .ancestors()
            .skip(1)
            .take_while(|ancestor| *ancestor != root)
        {
            match fs::symlink_metadata(ancestor) {
                Ok(metadata) if is_filesystem_link(&metadata) => {
                    return Err(denied(
                        "symlink_parent",
                        "Changes reached through symbolic links require review.",
                    ));
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Err(unverified_boundary()),
            }
            if git_repository_directory(ancestor).map_err(|_| unverified_boundary())? {
                return Err(denied(
                    "bare_git_repository",
                    "Changes inside a Git metadata directory require review.",
                ));
            }
        }
    }
    if git_repository_directory(workspace).map_err(|_| unverified_boundary())? {
        return Err(denied(
            "bare_git_repository",
            "Changes inside a Git metadata directory require review.",
        ));
    }
    match fs::symlink_metadata(path) {
        Ok(metadata) if is_filesystem_link(&metadata) => {
            return Err(denied(
                "symlink_target",
                "Changes to symbolic links require review.",
            ));
        }
        Ok(metadata) => {
            if !metadata.is_file() {
                return Err(denied(
                    "non_regular_file",
                    "Changes to non-regular files require review.",
                ));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::MetadataExt;
                if metadata.nlink() > 1 {
                    return Err(denied(
                        "hard_link_target",
                        "Changes to hard-linked files require review.",
                    ));
                }
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(_) => return Err(unverified_boundary()),
    }
    Ok(())
}

fn outside_change_root() -> AutoSafeDecision {
    denied(
        "workspace_boundary",
        "A changed path is outside the selected environment or is the environment itself.",
    )
}

fn is_filesystem_link(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
        metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
    }
    #[cfg(not(windows))]
    metadata.file_type().is_symlink()
}

fn git_repository_directory(path: &Path) -> std::io::Result<bool> {
    fn exists(path: &Path) -> std::io::Result<bool> {
        match fs::symlink_metadata(path) {
            Ok(_) => Ok(true),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(error) => Err(error),
        }
    }
    Ok(exists(&path.join("HEAD"))?
        && (exists(&path.join("commondir"))?
            || (exists(&path.join("objects"))? && exists(&path.join("refs"))?)))
}

fn verify_change_names(relative: &Path) -> Result<(), AutoSafeDecision> {
    let mut components = relative.components().peekable();
    while let Some(component) = components.next() {
        let Component::Normal(name) = component else {
            // A raw parent traversal prevents a reliable lexical safety check.
            return Err(denied(
                "workspace_boundary",
                "A changed path contains a parent traversal.",
            ));
        };
        let name = name.to_str().ok_or_else(unverified_boundary)?;
        if ambiguous_change_name(name) {
            return Err(denied(
                "ambiguous_file_change_path",
                "A changed path has a name that may alias another filesystem entry.",
            ));
        }
        let name = name.to_ascii_lowercase();
        if name == ".git" {
            return Err(denied(
                "git_metadata",
                "Changes to Git metadata require review.",
            ));
        }
        if sensitive_change_name(&name, components.peek().is_some()) {
            return Err(denied(
                "sensitive_file_change",
                "Changes to hidden paths, tool instructions, or credentials require review.",
            ));
        }
    }
    Ok(())
}

fn ambiguous_change_name(name: &str) -> bool {
    name.ends_with(['.', ' '])
        || name.contains(':')
        || name
            .as_bytes()
            .windows(2)
            .any(|pair| pair[0] == b'~' && pair[1].is_ascii_digit())
        || name.chars().any(|c| {
            c.is_control()
                || matches!(
                    c,
                    '\u{00AD}' | '\u{034F}' | '\u{061C}' | '\u{115F}'..='\u{1160}'
                    | '\u{17B4}'..='\u{17B5}' | '\u{180B}'..='\u{180F}'
                    | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}'
                    | '\u{2060}'..='\u{206F}' | '\u{3164}' | '\u{FE00}'..='\u{FE0F}'
                    | '\u{FEFF}' | '\u{FFA0}' | '\u{FFF0}'..='\u{FFF8}'
                    | '\u{1BCA0}'..='\u{1BCA3}' | '\u{1D173}'..='\u{1D17A}'
                    | '\u{E0000}'..='\u{E0FFF}' | '\u{017F}' | '\u{212A}'
                    | '\u{0130}' | '\u{0131}'
                )
        })
}

fn sensitive_change_name(name: &str, is_directory: bool) -> bool {
    // Hidden directories can carry executable tool configuration. Only
    // explicitly recognized inert dotfiles are eligible as leaves.
    if name.starts_with('.') {
        return is_directory
            || !matches!(
                name,
                ".gitignore"
                    | ".editorconfig"
                    | ".prettierignore"
                    | ".eslintignore"
                    | ".dockerignore"
                    | ".nvmrc"
                    | ".node-version"
                    | ".python-version"
                    | ".ruby-version"
                    | ".tool-versions"
                    | ".keep"
                    | ".gitkeep"
            );
    }
    // Case-insensitive file systems fold these onto ASCII letter pairs, so a
    // new `paßword.txt` would open `password.txt`.
    let folded = name
        .replace(['ß', 'ẞ'], "ss")
        .replace('\u{FB00}', "ff")
        .replace('\u{FB01}', "fi")
        .replace('\u{FB02}', "fl")
        .replace('\u{FB03}', "ffi")
        .replace('\u{FB04}', "ffl")
        .replace(['\u{FB05}', '\u{FB06}'], "st");
    let name = folded.as_str();
    // Tools load variants such as AGENTS.override.md and CLAUDE.local.md with
    // the same authority as the plain name.
    let instruction_file = name.ends_with(".md")
        && ["agents.", "claude.", "gemini.", "skill."]
            .iter()
            .any(|prefix| name.starts_with(prefix));
    if instruction_file
        || matches!(name, "authorized_keys" | "known_hosts")
        || name.starts_with("id_")
    {
        return true;
    }

    // Credential terms must be complete words in a directory or file name,
    // including the extension. For example, api-token, db.secret and
    // secrets-guide are manual, while tokenizer is eligible.
    name.split(|c: char| !c.is_alphanumeric()).any(|word| {
        matches!(
            word.strip_suffix('s').unwrap_or(word),
            "credential" | "password" | "passwd" | "secret" | "token" | "keychain"
        )
    }) || (!is_directory
        && [".pem", ".key", ".p12", ".pfx", ".ppk", ".kdbx"]
            .iter()
            .any(|extension| name.ends_with(extension)))
}

fn references_external_path(
    workspace_path: &Path,
    cwd: &Path,
    arguments: &[&str],
) -> Result<bool, ()> {
    for raw_argument in arguments {
        let argument = raw_argument
            .split_once('=')
            .map(|(_, value)| value)
            .unwrap_or(raw_argument)
            .trim_matches(['\'', '"']);
        if argument.is_empty() || argument.starts_with('-') {
            continue;
        }
        let path = Path::new(argument);
        let looks_like_path = argument.contains('/')
            || argument.contains('\\')
            || path
                .components()
                .any(|component| component == Component::ParentDir);
        if !path.is_absolute() && !looks_like_path {
            continue;
        }
        let candidate = if path.is_absolute() {
            path.to_path_buf()
        } else {
            cwd.join(path)
        };
        if !verified_within(workspace_path, &candidate)? {
            return Ok(true);
        }
    }
    Ok(false)
}

fn allowed(rule: &'static str, reason: &str) -> AutoSafeDecision {
    AutoSafeDecision {
        safe: true,
        rule,
        reason: reason.to_string(),
    }
}

fn denied(rule: &'static str, reason: &str) -> AutoSafeDecision {
    AutoSafeDecision {
        safe: false,
        rule,
        reason: reason.to_string(),
    }
}

fn unverified_boundary() -> AutoSafeDecision {
    denied(
        "unverified_workspace_boundary",
        "This path could not be verified inside the project. Review this action manually.",
    )
}

fn unwrap_login_shell(command: &str) -> Option<&str> {
    let marker = " -lc ";
    let index = command.find(marker)?;
    // The prefix must be exactly one system shell. Matching only the final path
    // component would let `python3 -c '…' /bin/sh -lc 'git status'` or a
    // workspace-written `./sh` hide an arbitrary program behind a safe command.
    let shell = command[..index].trim();
    if !matches!(
        shell,
        "sh" | "bash"
            | "zsh"
            | "/bin/sh"
            | "/bin/bash"
            | "/bin/zsh"
            | "/usr/bin/sh"
            | "/usr/bin/bash"
            | "/usr/bin/zsh"
    ) {
        return None;
    }
    let wrapped = command[index + marker.len()..].trim();
    if wrapped.len() >= 2 {
        let first = wrapped.as_bytes()[0];
        let last = wrapped.as_bytes()[wrapped.len() - 1];
        if (first == b'\'' && last == b'\'') || (first == b'"' && last == b'"') {
            return Some(&wrapped[1..wrapped.len() - 1]);
        }
    }
    Some(wrapped)
}

fn contains_shell_control(command: &str) -> bool {
    ["&&", "||", ";", "|", ">", "<", "`", "$(", "\n", "\r"]
        .iter()
        .any(|marker| command.contains(marker))
}

fn verified_within(root: &Path, candidate: &Path) -> Result<bool, ()> {
    if !root.is_absolute() || !candidate.is_absolute() {
        return Err(());
    }
    let root = fs::canonicalize(root).map_err(|_| ())?;
    let candidate = resolve_boundary_path(candidate)?;
    Ok(candidate == root || candidate.starts_with(&root))
}

fn resolve_boundary_path(path: &Path) -> Result<PathBuf, ()> {
    if !path.is_absolute() {
        return Err(());
    }

    let mut ancestor = path.to_path_buf();
    let mut suffix = Vec::new();
    loop {
        match fs::canonicalize(&ancestor) {
            Ok(mut canonical) => {
                for component in suffix.iter().rev() {
                    canonical.push(component);
                }
                return Ok(canonical);
            }
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(()),
            Err(_) => {}
        }

        // If an entry exists but canonicalization returned NotFound, it is commonly a
        // dangling symlink. Treat it as ambiguous instead of appending it as a new leaf.
        match fs::symlink_metadata(&ancestor) {
            Ok(_) => return Err(()),
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(()),
            Err(_) => {}
        }

        let component = ancestor.components().next_back().ok_or(())?;
        match component {
            Component::Normal(name) => suffix.push(name.to_os_string()),
            Component::CurDir => {}
            Component::ParentDir => return Err(()),
            Component::RootDir | Component::Prefix(_) => return Err(()),
        }
        if !ancestor.pop() {
            return Err(());
        }
        if suffix.is_empty() {
            continue;
        }
        if let Ok(mut canonical) = fs::canonicalize(&ancestor) {
            for component in suffix.iter().rev() {
                canonical.push(component);
            }
            return Ok(canonical);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::OnceLock;
    use uuid::Uuid;

    fn inspect<'a>(command: Option<&'a str>, cwd: &'a str) -> AutoSafeInspection<'a> {
        let workspace = test_workspace();
        let cwd = mapped_test_path(cwd);
        AutoSafeInspection {
            action_type: "command",
            effective_sandbox: SandboxLevel::WorkspaceWrite,
            requests_network_access: false,
            requests_additional_filesystem_access: false,
            workspace_path: workspace,
            cwd,
            file_changes: None,
            requests_session_grant: false,
            command,
        }
    }

    fn test_workspace() -> &'static Path {
        static WORKSPACE: OnceLock<PathBuf> = OnceLock::new();
        WORKSPACE
            .get_or_init(|| {
                let workspace = std::env::temp_dir()
                    .join(format!("cnerd-policy-tests-{}", std::process::id()))
                    .join("workspace")
                    .join("project");
                fs::create_dir_all(workspace.join("src-tauri"))
                    .expect("create shared policy workspace");
                workspace
            })
            .as_path()
    }

    fn mapped_test_path(path: &str) -> &'static Path {
        let workspace = test_workspace();
        let mapped = if let Some(relative) = path.strip_prefix("/workspace/project") {
            workspace.join(relative.trim_start_matches('/'))
        } else if let Some(relative) = path.strip_prefix("/workspace/") {
            workspace.parent().expect("workspace parent").join(relative)
        } else {
            PathBuf::from(path)
        };
        if path.starts_with("/workspace/") {
            fs::create_dir_all(&mapped).expect("create mapped policy path");
        }
        Box::leak(mapped.into_boxed_path())
    }

    #[test]
    fn machine_ceiling_clamps_workspace_write() {
        let policy = effective_policy(
            SandboxLevel::WorkspaceWrite,
            SandboxLevel::ReadOnly,
            ApprovalMode::Manual,
            EscalationPolicy::Ask,
        );
        assert_eq!(policy.effective, SandboxLevel::ReadOnly);
        assert!(policy.clamp_reason.is_some());
    }

    #[test]
    fn auto_safe_requires_review_for_project_code_and_build_tools() {
        let decision = classify_auto_safe(&inspect(
            Some("/bin/zsh -lc 'cargo test --manifest-path src-tauri/Cargo.toml'"),
            "/workspace/project/src-tauri",
        ));
        assert_eq!(decision.rule, "unknown_executable");
        assert!(
            !decision.safe,
            "build and test code can execute project scripts"
        );
    }

    #[test]
    fn auto_safe_does_not_unwrap_a_shell_hidden_behind_another_program() {
        for command in [
            "python3 -c 'import os' /bin/sh -lc 'git status --short'",
            "./sh -lc 'git status --short'",
            "/workspace/project/bin/zsh -lc 'git status --short'",
            "env X=1 /bin/sh -lc 'git status --short'",
        ] {
            let decision = classify_auto_safe(&inspect(Some(command), "/workspace/project"));
            assert!(!decision.safe, "{command} must require review");
        }
        let decision = classify_auto_safe(&inspect(
            Some("/bin/zsh -lc 'git status --short'"),
            "/workspace/project",
        ));
        assert!(!decision.safe);
        assert_eq!(decision.rule, "unknown_executable");
    }

    #[test]
    fn git_status_requires_review_in_both_sandboxes() {
        let mut inspection = inspect(Some("git status --short"), "/workspace/project");
        for sandbox in [SandboxLevel::WorkspaceWrite, SandboxLevel::ReadOnly] {
            inspection.effective_sandbox = sandbox;
            let decision = classify_auto_safe(&inspection);
            assert_eq!(decision.rule, "unknown_executable");
            assert!(!decision.safe);
        }
        inspection.effective_sandbox = SandboxLevel::ReadOnly;

        inspection.command = Some("cargo test");
        let local_check = classify_auto_safe(&inspection);
        assert_eq!(local_check.rule, "unknown_executable");
        assert!(!local_check.safe);

        inspection.action_type = "file_change";
        inspection.command = None;
        let file_change = classify_auto_safe(&inspection);
        assert_eq!(file_change.rule, "read_only_sandbox");
        assert!(!file_change.safe);
    }

    #[test]
    fn git_in_a_workspace_subdirectory_requires_review() {
        let decision = classify_auto_safe(&inspect(
            Some("git status --short"),
            "/workspace/project/src-tauri",
        ));
        assert!(!decision.safe);
        assert_eq!(decision.rule, "unknown_executable");
    }

    #[test]
    fn auto_safe_rejects_external_command_arguments() {
        for command in [
            "prettier --write /tmp/outside.ts",
            "cargo test --manifest-path ../outside/Cargo.toml",
            "cargo test --manifest-path=/tmp/outside/Cargo.toml",
        ] {
            let decision = classify_auto_safe(&inspect(Some(command), "/workspace/project"));
            assert_eq!(decision.rule, "external_path", "{command}");
            assert!(!decision.safe, "{command} must require review");
        }

        let inside = classify_auto_safe(&inspect(
            Some("cargo test --manifest-path src-tauri/Cargo.toml"),
            "/workspace/project",
        ));
        assert!(!inside.safe, "project code must require review");
    }

    #[test]
    fn auto_safe_rejects_shell_chains_risky_git_and_outside_paths() {
        assert!(
            !classify_auto_safe(&inspect(
                Some("pnpm test && open report.html"),
                "/workspace/project",
            ))
            .safe
        );
        assert!(
            !classify_auto_safe(&inspect(Some("git push origin main"), "/workspace/project",)).safe
        );
        assert!(!classify_auto_safe(&inspect(Some("cargo test"), "/workspace/other",)).safe);
    }

    #[test]
    fn auto_safe_rejects_structured_permission_expansions() {
        let mut network = inspect(Some("git status --short"), "/workspace/project");
        network.requests_network_access = true;
        assert_eq!(classify_auto_safe(&network).rule, "network_access");

        let mut filesystem = inspect(Some("git status --short"), "/workspace/project");
        filesystem.requests_additional_filesystem_access = true;
        assert_eq!(classify_auto_safe(&filesystem).rule, "filesystem_expansion");
    }

    #[test]
    fn auto_safe_rejects_git_inspection_and_mutation() {
        for command in [
            "git branch -D main",
            "git branch feature",
            "git worktree lock ../other",
            "git worktree unlock ../other",
            "git worktree move ../other ../moved",
            "git diff --ext-diff",
            "git log --format=%x00",
        ] {
            assert!(
                !classify_auto_safe(&inspect(Some(command), "/workspace/project")).safe,
                "{command} must require review"
            );
        }
        for command in [
            "git status --porcelain=v1 --untracked-files=all",
            "git rev-parse --verify HEAD",
            "git branch --show-current",
            "git worktree list --porcelain",
        ] {
            assert!(
                !classify_auto_safe(&inspect(Some(command), "/workspace/project")).safe,
                "{command} must require review"
            );
        }
    }

    #[test]
    fn auto_safe_rejects_install_publish_and_general_program_execution() {
        for command in [
            "pnpm install",
            "npm add lodash",
            "yarn publish",
            "cargo install ripgrep",
            "cargo publish",
            "cargo run --bin helper",
            "node scripts/release.js",
            "xcrun notarytool submit artifact.dmg",
            "flutter build macos",
        ] {
            let decision = classify_auto_safe(&inspect(Some(command), "/workspace/project"));
            assert!(!decision.safe, "{command} must require review");
        }
    }

    #[test]
    fn auto_safe_does_not_trust_tool_names_or_project_scripts() {
        for command in [
            "pnpm test",
            "pnpm run lint",
            "npm run build",
            "yarn typecheck",
            "cargo check --workspace",
            "flutter analyze",
        ] {
            let decision = classify_auto_safe(&inspect(Some(command), "/workspace/project"));
            assert!(!decision.safe, "{command} must require review");
        }
        assert!(
            !classify_auto_safe(&inspect(Some("/tmp/git status"), "/workspace/project")).safe,
            "Git executables at explicit paths also require review"
        );
    }

    fn file_inspection<'a>(
        workspace: &'a Path,
        changes: &'a [FileChange<'a>],
    ) -> AutoSafeInspection<'a> {
        AutoSafeInspection {
            action_type: "file_change",
            workspace_path: workspace,
            cwd: workspace,
            file_changes: Some(changes),
            ..inspect(None, "/workspace/project")
        }
    }

    #[test]
    fn auto_safe_inspects_actual_patch_paths_in_a_checkout() {
        let root = std::env::temp_dir().join(format!("cnerd-policy-{}", Uuid::new_v4()));
        let workspace = root.join("token-app");
        fs::create_dir_all(workspace.join("src")).unwrap();
        fs::create_dir(root.join("objects")).unwrap();
        fs::create_dir(root.join("refs")).unwrap();
        fs::write(root.join("HEAD"), "").unwrap();
        fs::create_dir(workspace.join(".git")).unwrap();
        fs::write(workspace.join("src/edit.rs"), "").unwrap();
        fs::create_dir_all(workspace.join("nested/.git")).unwrap();
        fs::create_dir_all(workspace.join("bare/objects")).unwrap();
        fs::create_dir_all(workspace.join("bare/refs")).unwrap();
        fs::write(workspace.join("bare/HEAD"), "").unwrap();
        fs::create_dir(workspace.join("linked")).unwrap();
        fs::write(workspace.join("linked/.git"), "gitdir: elsewhere").unwrap();

        let new_path = workspace.join("src/new.rs");
        let edit_path = workspace.join("src/edit.rs");
        let add = FileChange::Add(&new_path);
        let edit = FileChange::Update(&edit_path);
        let allowed = [add.clone(), edit.clone()];
        let decision = classify_auto_safe(&file_inspection(&workspace, &allowed));
        assert!(decision.safe, "{decision:?}");
        assert!(decision.reason.contains("Reported paths: 2."));
        let relative = [FileChange::Add(Path::new("other.rs"))];
        assert_eq!(
            classify_auto_safe(&AutoSafeInspection {
                cwd: &workspace.join("src"),
                ..file_inspection(&workspace, &relative)
            })
            .rule,
            "unknown_file_change_paths"
        );
        for path in [
            "src/hooks/useThing.ts",
            "config/app.ts",
            "src/tokenizer.rs",
            "docs/日本語.md",
            ".gitignore",
            "docs/.editorconfig",
            "alternate/hooks/pre-commit",
            "alternate/config",
        ] {
            let absolute = workspace.join(path);
            let decision =
                classify_auto_safe(&file_inspection(&workspace, &[FileChange::Add(&absolute)]));
            assert!(decision.safe, "{path}: {decision:?}");
        }

        for changes in [None, Some(&[][..])] {
            assert_eq!(
                classify_auto_safe(&AutoSafeInspection {
                    file_changes: changes,
                    ..file_inspection(&workspace, &allowed)
                })
                .rule,
                "unknown_file_change_paths"
            );
        }

        let outside = root.join("external.rs");
        let escaped = workspace.join("../traversal.rs");
        for (path, expected) in [
            (outside.as_path(), "workspace_boundary"),
            (escaped.as_path(), "workspace_boundary"),
            (Path::new("src/.GiT/index"), "git_metadata"),
            (Path::new("nested/.git/index"), "git_metadata"),
            (Path::new("linked/.git"), "git_metadata"),
            (Path::new("bare/description"), "bare_git_repository"),
            (Path::new("bare/hooks/pre-commit"), "bare_git_repository"),
            (Path::new("bare/config"), "bare_git_repository"),
            (Path::new("src"), "non_regular_file"),
            (Path::new("src/.env.local"), "sensitive_file_change"),
            (Path::new("src/private.pem"), "sensitive_file_change"),
            (Path::new("src/credentials.json"), "sensitive_file_change"),
            (Path::new("src/.ssh/settings"), "sensitive_file_change"),
            (
                Path::new(".github/workflows/release.yml"),
                "sensitive_file_change",
            ),
            (Path::new(".gitmodules"), "sensitive_file_change"),
            (Path::new(".gitattributes"), "sensitive_file_change"),
            (Path::new("docs/AgEnTs.md"), "sensitive_file_change"),
            (Path::new("docs/secrets-guide.md"), "sensitive_file_change"),
            (Path::new("docs/api-token.txt"), "sensitive_file_change"),
            (Path::new("docs/password.txt"), "sensitive_file_change"),
            (Path::new("docs/.prettierrc.yaml"), "sensitive_file_change"),
            (Path::new("AGENTS.override.md"), "sensitive_file_change"),
            (Path::new("docs/CLAUDE.local.md"), "sensitive_file_change"),
            (Path::new("secrets/prod.json"), "sensitive_file_change"),
            (Path::new("src/api.token"), "sensitive_file_change"),
            (
                Path::new("docs/pa\u{00DF}word.txt"),
                "sensitive_file_change",
            ),
        ] {
            let path = workspace.join(path);
            let changes = [edit.clone(), FileChange::Add(&path)];
            let decision = classify_auto_safe(&file_inspection(&workspace, &changes));
            assert!(!decision.safe, "{path:?}");
            assert_eq!(decision.rule, expected, "{path:?}");
        }
        let deleted = [FileChange::Delete(Path::new("src/edit.rs"))];
        assert_eq!(
            classify_auto_safe(&file_inspection(&workspace, &deleted)).rule,
            "file_deletion"
        );
        let moved = [FileChange::Move(&edit_path, &outside)];
        assert_eq!(
            classify_auto_safe(&file_inspection(&workspace, &moved)).rule,
            "workspace_boundary"
        );
        let moved = [FileChange::Move(&outside, &edit_path)];
        assert_eq!(
            classify_auto_safe(&file_inspection(&workspace, &moved)).rule,
            "workspace_boundary"
        );
        assert_eq!(
            classify_auto_safe(&AutoSafeInspection {
                requests_session_grant: true,
                ..file_inspection(&workspace, &allowed)
            })
            .rule,
            "session_grant"
        );

        let bare_workspace = workspace.join("bare");
        let description = bare_workspace.join("description");
        let bare_edit = [FileChange::Add(&description)];
        assert_eq!(
            classify_auto_safe(&file_inspection(&bare_workspace, &bare_edit)).rule,
            "bare_git_repository"
        );

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn file_change_name_gate_covers_tool_metadata_and_instructions() {
        for name in [
            ".codex/config.toml",
            ".codex/agents/build.toml",
            ".agents/skills/readme/SKILL.md",
            ".cnerd/settings",
            ".claude/settings.local.json",
            ".claude/agents/build.md",
            ".mcp.json",
            ".cargo/config.toml",
            ".vscode/tasks.json",
            ".devcontainer/devcontainer.json",
            ".github/actions/build/action.yml",
            ".circleci/config.yml",
            ".gitlab-ci.yml",
            ".pre-commit-config.yaml",
            ".husky/_/entry",
            ".keep/content",
            ".npmrc",
            ".eslintrc.js",
            "docs/CLAUDE.md",
            "GEMINI.md",
            "SKILL.md",
            "authorized_keys",
        ] {
            assert_eq!(
                verify_change_names(Path::new(name)).unwrap_err().rule,
                "sensitive_file_change",
                "{name}"
            );
        }
    }

    #[test]
    fn file_change_name_gate_rejects_ambiguous_components_on_every_platform() {
        for component in [
            "notes.",
            "notes ",
            "notes:stream",
            "notes\u{0007}",
            "notes\u{017f}",
            "notes\u{212a}",
            "notes~1",
            "notes\u{00ad}",
            "notes\u{034f}",
            "notes\u{061c}",
            "notes\u{115f}",
            "notes\u{17b5}",
            "notes\u{180f}",
            "notes\u{200b}",
            "notes\u{202e}",
            "notes\u{206f}",
            "notes\u{3164}",
            "notes\u{fe0f}",
            "notes\u{feff}",
            "notes\u{ffa0}",
            "notes\u{fff8}",
            "notes\u{e0fff}",
        ] {
            assert!(ambiguous_change_name(component), "{component:?}");
        }
        assert!(verify_change_names(Path::new("docs/日本語.md")).is_ok());
        assert!(verify_change_names(Path::new("docs/draft~final.md")).is_ok());
    }

    #[cfg(windows)]
    #[test]
    fn file_changes_accept_matching_verbatim_and_ordinary_windows_roots() {
        let root = std::env::temp_dir().join(format!("cnerd-verbatim-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let workspace = root.canonicalize().unwrap();
        let candidate = dunce::simplified(&workspace).join("docs/notes.md");
        let decision =
            classify_auto_safe(&file_inspection(&workspace, &[FileChange::Add(&candidate)]));
        assert!(decision.safe, "{decision:?}");
        fs::remove_dir(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn auto_safe_inspects_filesystem_aliases() {
        use std::os::unix::fs::symlink;

        let root = std::env::temp_dir().join(format!("cnerd-policy-links-{}", Uuid::new_v4()));
        let workspace = root.join("checkout");
        let outside = root.join("outside");
        fs::create_dir_all(workspace.join(".git")).unwrap();
        fs::create_dir_all(outside.join("subdir")).unwrap();
        fs::write(workspace.join("local.ts"), "").unwrap();
        symlink(outside.join("subdir"), workspace.join("escape")).unwrap();
        symlink(workspace.join(".git"), workspace.join("metadata")).unwrap();
        symlink("local.ts", workspace.join("linked.ts")).unwrap();
        fs::create_dir(workspace.join("local")).unwrap();
        symlink("local", workspace.join("linked-parent")).unwrap();
        symlink("missing", workspace.join("dangling")).unwrap();
        fs::hard_link(workspace.join("local.ts"), workspace.join("alias.ts")).unwrap();

        for (path, rule) in [
            ("escape/new.ts", "workspace_boundary"),
            ("escape/../new.ts", "workspace_boundary"),
            ("metadata/new.ts", "git_metadata"),
            ("linked.ts", "symlink_target"),
            ("linked-parent/new.ts", "symlink_parent"),
            ("dangling/new.ts", "unverified_workspace_boundary"),
            ("alias.ts", "hard_link_target"),
        ] {
            let absolute = workspace.join(path);
            let changes = [FileChange::Add(&absolute)];
            let decision = classify_auto_safe(&file_inspection(&workspace, &changes));
            assert!(!decision.safe, "{path}");
            assert_eq!(decision.rule, rule, "{path}");
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn auto_safe_rejects_unverifiable_roots_and_relative_candidates() {
        let missing_root = std::env::temp_dir().join(format!("missing-policy-{}", Uuid::new_v4()));
        let decision = classify_auto_safe(&AutoSafeInspection {
            action_type: "command",
            effective_sandbox: SandboxLevel::WorkspaceWrite,
            requests_network_access: false,
            requests_additional_filesystem_access: false,
            workspace_path: &missing_root,
            cwd: &missing_root,
            file_changes: None,
            requests_session_grant: false,
            command: Some("git status --short"),
        });
        assert_eq!(decision.rule, "unverified_workspace_boundary");

        let relative = classify_auto_safe(&AutoSafeInspection {
            action_type: "command",
            effective_sandbox: SandboxLevel::WorkspaceWrite,
            requests_network_access: false,
            requests_additional_filesystem_access: false,
            workspace_path: test_workspace(),
            cwd: Path::new("relative/path"),
            file_changes: None,
            requests_session_grant: false,
            command: Some("git status --short"),
        });
        assert_eq!(relative.rule, "unverified_workspace_boundary");
    }
}
