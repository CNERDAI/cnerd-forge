use std::{
    collections::BTreeSet,
    io,
    path::Path,
    process::{Command, Output},
};

pub(crate) fn command(root: &Path) -> Command {
    let mut command = Command::new("git");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    command
        .arg("-C")
        .arg(dunce::simplified(root))
        .args(["--no-pager", "-c", "core.fsmonitor=false"])
        .args(["-c", "core.pager=cat"])
        // Background maintenance follows file lists inside the Git directory,
        // such as the pack names in a multi-pack-index, and deletes what they
        // name. Forge never needs it to run as a side effect of its own commands.
        .args(["-c", "maintenance.auto=false", "-c", "gc.auto=0"])
        .args(["-c", "core.multiPackIndex=false"]);
    command
}

pub(crate) struct RepositoryFilters(Vec<String>);

impl RepositoryFilters {
    pub(crate) fn load(root: &Path) -> io::Result<Self> {
        let output = command(root)
            .env("LC_ALL", "C")
            .args([
                "config",
                "--show-scope",
                "--includes",
                "--null",
                "--name-only",
                "--list",
            ])
            .output()?;
        if !output.status.success() {
            let detail = String::from_utf8_lossy(&output.stderr);
            if detail.contains("unknown option `show-scope'") {
                return Err(io::Error::other("Git 2.26 or newer is required."));
            }
            return Err(io::Error::other(format!(
                "Could not inspect repository Git filters: {}",
                detail.trim()
            )));
        }
        let mut fields = output
            .stdout
            .strip_suffix(&[0])
            .filter(|bytes| !bytes.is_empty())
            .into_iter()
            .flat_map(|bytes| bytes.split(|byte| *byte == 0));
        let mut drivers = BTreeSet::new();
        while let Some(scope) = fields.next() {
            let key = fields.next().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Git returned incomplete scoped config",
                )
            })?;
            if !matches!(scope, b"local" | b"worktree") {
                continue;
            }
            let Some(subsection) = key.strip_prefix(b"filter.") else {
                continue;
            };
            let Some(end) = subsection.iter().rposition(|byte| *byte == b'.') else {
                continue;
            };
            let driver = std::str::from_utf8(&subsection[..end])
                .ok()
                .filter(|driver| !driver.contains('='))
                .ok_or_else(|| io::Error::new(
                    io::ErrorKind::InvalidData,
                    "The repository defines Git filters with an unsafe driver name (invalid UTF-8 or '=').",
                ))?;
            drivers.insert(driver.to_owned());
        }
        let overrides = drivers
            .into_iter()
            .flat_map(|driver| {
                [
                    ("clean", ""),
                    ("smudge", ""),
                    ("process", ""),
                    ("required", "false"),
                ]
                .map(|(setting, value)| format!("filter.{driver}.{setting}={value}"))
            })
            .collect();
        Ok(Self(overrides))
    }

    pub(crate) fn for_managed_worktree(root: &Path) -> io::Result<Self> {
        let filters = Self::load(root)
            .map_err(|error| io::Error::other(format!("{error} Create the worktree manually.")))?;
        if filters.0.is_empty() {
            Ok(filters)
        } else {
            Err(io::Error::other(
                "The repository defines Git filters. Create the worktree manually.",
            ))
        }
    }

    pub(crate) fn run(&self, root: &Path, args: &[&str]) -> io::Result<Output> {
        run_with_filters(root, args, Some(self))
    }
}

pub(crate) fn run(root: &Path, args: &[&str]) -> io::Result<Output> {
    run_with_filters(root, args, None)
}

fn run_with_filters(
    root: &Path,
    args: &[&str],
    filters: Option<&RepositoryFilters>,
) -> io::Result<Output> {
    guarded_command(root, args, filters)?.output()
}

fn guarded_command(
    root: &Path,
    args: &[&str],
    filters: Option<&RepositoryFilters>,
) -> io::Result<Command> {
    let mut git = command(root);
    let worktree_remove = matches!(args, ["worktree", "remove", ..]);
    let worktree_add = matches!(args, ["worktree", "add", ..]);
    let guarded_operation = matches!(
        args,
        [
            "rev-parse" | "rev-list" | "symbolic-ref" | "ls-files" | "status" | "diff",
            ..
        ] | ["remote", "get-url", ..]
            | ["worktree", "list", ..]
            | ["branch", "--list", ..]
            | ["check-ref-format", ..]
            // Forge's own bookkeeping; the repository's hooks must not run for it.
            | ["branch", "-d", ..]
            | ["update-ref", ..]
            | ["worktree", "unlock", ..]
    );
    if guarded_operation || worktree_add || worktree_remove {
        let null_device = if cfg!(windows) { "NUL" } else { "/dev/null" };
        git.arg("-c").arg(format!("core.hooksPath={null_device}"));
        // Guarded operations must not fetch promised objects via repository transports.
        git.env("GIT_NO_LAZY_FETCH", "1")
            // A non-empty value that names no protocol: an empty variable may not survive on Windows.
            .env("GIT_ALLOW_PROTOCOL", ":");
    }
    if worktree_add {
        // Refuse the checkout rather than leaving files without their smudge filters.
        RepositoryFilters::for_managed_worktree(root)?;
    }
    if worktree_remove {
        let ["worktree", "remove", "--", target] = args else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Expected a worktree removal path after --.",
            ));
        };
        let primary_filters = RepositoryFilters::load(root)?;
        let target_filters = RepositoryFilters::load(&root.join(target))?;
        for setting in primary_filters.0.iter().chain(&target_filters.0) {
            git.arg("-c").arg(setting);
        }
    }
    if matches!(args.first().copied(), Some("status" | "diff")) {
        git.args([
            "-c",
            "status.submoduleSummary=false",
            "-c",
            "diff.submodule=short",
        ]);

        let loaded;
        let filters = match filters {
            Some(filters) => filters,
            None => {
                loaded = RepositoryFilters::load(root)?;
                &loaded
            }
        };
        for setting in &filters.0 {
            git.arg("-c").arg(setting);
        }
        git.arg(args[0]).arg("--ignore-submodules=dirty");
        if args[0] == "diff" {
            git.args(["--no-ext-diff", "--no-textconv"]);
        }
        git.args(&args[1..]);
    } else {
        git.args(args);
    }
    Ok(git)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("forge-git-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        assert!(run(&root, &["init"]).unwrap().status.success());
        root
    }

    fn setup(root: &Path, args: &[&str]) -> String {
        let output = run(root, args).unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    fn commit_fixture(root: &Path) {
        setup(
            root,
            &[
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "--allow-empty",
                "-m",
                "fixture",
            ],
        );
    }

    #[test]
    fn worktree_add_disables_lazy_fetch_and_transports() {
        let root = fixture();
        std::fs::write(root.join("notes.txt"), "fixture contents").unwrap();
        setup(&root, &["add", "notes.txt"]);
        commit_fixture(&root);
        let blob = setup(&root, &["rev-parse", "HEAD:notes.txt"]);
        let (prefix, suffix) = blob.trim().split_at(2);
        std::fs::remove_file(root.join(".git/objects").join(prefix).join(suffix)).unwrap();
        for (key, value) in [
            ("core.repositoryFormatVersion", "1"),
            ("extensions.partialClone", "origin"),
            ("remote.origin.promisor", "true"),
            ("remote.origin.url", "./unavailable-origin"),
        ] {
            setup(&root, &["config", "--local", key, value]);
        }
        let mut git =
            guarded_command(&root, &["worktree", "add", "--detach", "linked"], None).unwrap();
        assert_worktree_guards(&git);
        let result = git.output().unwrap();
        std::fs::remove_dir_all(root).unwrap();
        assert!(!result.status.success());
        let detail = String::from_utf8_lossy(&result.stderr);
        assert!(detail.contains(blob.trim()), "{detail}");
    }

    #[test]
    fn worktree_remove_includes_primary_and_worktree_filter_overrides() {
        let root = fixture();
        commit_fixture(&root);
        setup(&root, &["worktree", "add", "--detach", "linked"]);
        let linked = root.join("linked");
        setup(
            &root,
            &["config", "--local", "extensions.worktreeConfig", "true"],
        );
        setup(
            &root,
            &["config", "--worktree", "filter.primary.required", "true"],
        );
        setup(
            &linked,
            &["config", "--worktree", "filter.linked.required", "true"],
        );
        let mut git =
            guarded_command(&root, &["worktree", "remove", "--", "linked"], None).unwrap();
        assert_worktree_guards(&git);
        for driver in ["primary", "linked"] {
            for setting in ["clean=", "smudge=", "process=", "required=false"] {
                let expected = format!("filter.{driver}.{setting}");
                assert!(
                    git.get_args().any(|arg| arg == expected.as_str()),
                    "{expected}"
                );
            }
        }
        let result = git.output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        assert!(!linked.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn deleting_a_branch_does_not_run_repository_hooks() {
        use std::os::unix::fs::PermissionsExt;

        let root = fixture();
        commit_fixture(&root);
        setup(&root, &["branch", "leftover"]);
        let marker = root.join("hook-ran");
        let hook = root.join(".git/hooks/reference-transaction");
        std::fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", marker.display())).unwrap();
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();

        let output = run(&root, &["branch", "-d", "--", "leftover"]).unwrap();
        let ran = marker.exists();
        std::fs::remove_dir_all(&root).unwrap();
        assert!(output.status.success());
        assert!(!ran);
    }

    #[test]
    fn update_ref_bookkeeping_uses_git_guards() {
        let root = fixture();
        let args = &["update-ref", "refs/remotes/origin/main", "HEAD"];
        let command = guarded_command(&root, args, None).unwrap();
        assert_worktree_guards(&command);
        std::fs::remove_dir_all(root).unwrap();
    }

    fn assert_worktree_guards(git: &Command) {
        let env: std::collections::BTreeMap<_, _> = git.get_envs().collect();
        assert_eq!(
            env.get(std::ffi::OsStr::new("GIT_NO_LAZY_FETCH"))
                .copied()
                .flatten(),
            Some("1".as_ref())
        );
        assert_eq!(
            env.get(std::ffi::OsStr::new("GIT_ALLOW_PROTOCOL"))
                .copied()
                .flatten(),
            Some(":".as_ref())
        );
        let hooks = if cfg!(windows) {
            "core.hooksPath=NUL"
        } else {
            "core.hooksPath=/dev/null"
        };
        assert!(git.get_args().any(|arg| arg == hooks));
    }

    #[cfg(unix)]
    #[test]
    fn unsafe_repository_filter_names_fail_closed() {
        use std::io::Write;

        let root = fixture();
        for driver in [b"unsafe=driver".as_slice(), b"unsafe-\xff".as_slice()] {
            let mut config = std::fs::OpenOptions::new()
                .append(true)
                .open(root.join(".git/config"))
                .unwrap();
            config.write_all(b"\n[filter \"").unwrap();
            config.write_all(driver).unwrap();
            config.write_all(b"\"]\n clean = false\n").unwrap();
            for args in [["status"].as_slice(), ["diff"].as_slice()] {
                assert!(
                    run(&root, args)
                        .unwrap_err()
                        .to_string()
                        .contains("unsafe driver name")
                );
            }
            // Remove the fixture key so the next case reaches its own invalid driver.
            let config_path = root.join(".git/config");
            let bytes = std::fs::read(&config_path).unwrap();
            let start = bytes
                .windows(9)
                .position(|bytes| bytes == b"\n[filter ")
                .unwrap();
            std::fs::write(config_path, &bytes[..start]).unwrap();
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn included_local_filters_are_disabled_and_global_only_filters_remain_active() {
        // Isolate config in a separate test process without modifying the parent environment.
        const CHILD_CONFIG: &str = "FORGE_TEST_SCOPED_FILTER_CONFIG";
        if std::env::var_os(CHILD_CONFIG).is_none() {
            let root = fixture();
            let global = root.join("global.config");
            std::fs::write(
                &global,
                "[filter \"trusted\"]\n clean = tr a-z A-Z\n required = true\n",
            )
            .unwrap();
            let child = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "git_command::tests::included_local_filters_are_disabled_and_global_only_filters_remain_active"])
                .env("GIT_CONFIG_GLOBAL", &global)
                .env(CHILD_CONFIG, &global)
                .output()
                .unwrap();
            std::fs::remove_dir_all(root).unwrap();
            assert!(
                child.status.success(),
                "{}",
                String::from_utf8_lossy(&child.stdout)
            );
            return;
        }

        let root = fixture();
        let setup = |args: &[&str]| {
            let output = run(&root, args).unwrap();
            assert!(
                output.status.success(),
                "{}",
                String::from_utf8_lossy(&output.stderr)
            );
        };
        std::fs::write(
            root.join(".gitattributes"),
            "source filter=trusted\nlocal filter=fixture\n",
        )
        .unwrap();
        std::fs::write(root.join("source"), "filtered\n").unwrap();
        std::fs::write(root.join("local"), "local\n").unwrap();
        setup(&["add", "."]);
        setup(&[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-m",
            "fixture",
        ]);
        std::fs::write(
            root.join(".git/fixture.config"),
            "[filter \"fixture\"]\n clean = touch filter-ran; cat\n required = true\n",
        )
        .unwrap();
        setup(&["config", "--local", "include.path", "fixture.config"]);
        std::fs::remove_file(root.join("source")).unwrap();
        std::fs::write(root.join("source"), "filtered\n").unwrap();
        std::fs::write(root.join("local"), "LOCAL\n").unwrap();
        let inspected = crate::repository::inspect(&root, "fixture").unwrap();
        assert_eq!(inspected.changes.len(), 1);
        assert_eq!(inspected.changes[0].path, "local");
        let status = run(&root, &["status", "--short"]).unwrap();
        assert!(status.status.success());
        assert_eq!(String::from_utf8_lossy(&status.stdout), " M local\n");
        assert!(!root.join("filter-ran").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn repository_fsmonitor_configuration_is_overridden() {
        let root = std::env::temp_dir().join(format!("forge-git-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        for args in [
            ["init"].as_slice(),
            ["config", "--local", "core.fsmonitor", "fixture-monitor"].as_slice(),
        ] {
            assert!(run(&root, args).unwrap().status.success());
        }
        let result = run(&root, &["config", "--get", "core.fsmonitor"]).unwrap();
        assert!(result.status.success());
        assert_eq!(String::from_utf8_lossy(&result.stdout).trim(), "false");
        std::fs::remove_dir_all(root).unwrap();
    }
}
