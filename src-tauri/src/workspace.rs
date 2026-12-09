use std::path::Path;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceStatus {
    pub name: String,
    pub workspace_path: String,
    pub workspace_kind: String,
    pub branch: String,
    pub is_dirty: bool,
}

pub fn inspect_workspace(candidate: &str) -> Result<WorkspaceStatus, String> {
    let candidate_path = Path::new(candidate);
    if !candidate_path.exists() {
        return Err(format!("The selected folder does not exist: {candidate}"));
    }
    if !candidate_path.is_dir() {
        return Err("Choose a project folder.".to_string());
    }

    let selected = candidate_path
        .canonicalize()
        .map_err(|error| format!("Could not resolve the project folder: {error}"))?;

    if let Ok(root_output) = git(&selected, &["rev-parse", "--show-toplevel"]) {
        let root = Path::new(root_output.trim())
            .canonicalize()
            .map_err(|error| format!("Could not resolve the Git repository path: {error}"))?;
        // An ancestor checkout is valid only if it owns the same Git directory.
        if !selected.starts_with(&root)
            || (root != selected && !shares_checkout_root(&selected, &root)?)
            || !owns_git_dir(&root)?
        {
            return Err("The selected folder's Git configuration points outside it.".to_string());
        }
        let branch = git(&root, &["symbolic-ref", "--quiet", "--short", "HEAD"])
            .or_else(|_| git(&root, &["rev-parse", "--short", "HEAD"]))?
            .trim()
            .to_string();
        let dirty = !git(
            &root,
            &["status", "--porcelain", "--untracked-files=normal"],
        )?
        .trim()
        .is_empty();

        return Ok(status_for_path(root, "git", branch, dirty));
    }

    Ok(status_for_path(selected, "folder", String::new(), false))
}

fn shares_checkout_root(selected: &Path, root: &Path) -> Result<bool, String> {
    Ok(std::fs::symlink_metadata(root.join(".git")).is_ok()
        && absolute_git_dir(selected)? == absolute_git_dir(root)?)
}

/// A `.git` file or link can name any Git directory, including another
/// repository's. Accept it only when that directory points back at this root.
fn owns_git_dir(root: &Path) -> Result<bool, String> {
    let dot_git = root.join(".git");
    let Ok(metadata) = std::fs::symlink_metadata(&dot_git) else {
        return Ok(false);
    };
    if metadata.file_type().is_symlink() {
        return Ok(false);
    }
    // Windows canonical paths are verbatim (`\\?\`) and cannot take a relative
    // join with `..` or `/`, so join onto the simplified form.
    let root = dunce::simplified(root);
    let git_dir = absolute_git_dir(root)?;
    let canonical_git_dir = git_dir.clone();
    let git_dir = dunce::simplified(&git_dir);
    // A `commondir` file can redirect refs and objects to another repository.
    // Only a linked worktree may differ, and only as `<common>/worktrees/<name>`.
    let common = git(root, &["rev-parse", "--git-common-dir"])?;
    let Ok(common) = root
        .join(common.trim_end_matches(['\r', '\n']))
        .canonicalize()
    else {
        return Ok(false);
    };
    if common != canonical_git_dir
        && canonical_git_dir.parent() != Some(common.join("worktrees").as_path())
    {
        return Ok(false);
    }
    // Newer Git lets config name another repository for refs, or any path for
    // a submodule's Git directory.
    if config_leaves_git_dir(root, None) {
        return Ok(false);
    }
    // Git does not validate paths when it loads an index, so an entry can name
    // a file outside the checkout for `git restore` or `git rm` to overwrite.
    if !crate::git_command::run(root, &["ls-files", "-z"])
        .is_ok_and(|output| output.status.success() && !names_outside_path(&output.stdout))
    {
        return Ok(false);
    }
    // The directories are in place, but links inside them could still hand
    // refs or objects to another repository.
    if has_linked_metadata(git_dir)
        || (common != canonical_git_dir && has_linked_metadata(dunce::simplified(&common)))
    {
        return Ok(false);
    }
    if metadata.is_dir() {
        return Ok(dot_git
            .canonicalize()
            .is_ok_and(|path| path == canonical_git_dir));
    }
    // Linked worktree: its metadata directory records this `.git` file, as an
    // absolute path or one relative to that directory.
    if let Ok(pointer) = std::fs::read_to_string(git_dir.join("gitdir")) {
        return Ok(git_dir
            .join(pointer.trim_end_matches(['\r', '\n']))
            .canonicalize()
            .is_ok_and(|path| dot_git.canonicalize().is_ok_and(|own| own == path)));
    }
    // Submodule or separate Git directory: its config names this work tree.
    let Ok(worktree) = git(root, &["config", "--get", "core.worktree"]) else {
        return Ok(false);
    };
    Ok(git_dir
        .join(worktree.trim_end_matches(['\r', '\n']))
        .canonicalize()
        .is_ok_and(|path| dunce::simplified(&path) == root))
}

/// Settings that let a submodule's Git directory live anywhere, including in
/// another repository or in a place the link walk does not open.
const SUBMODULE_GIT_DIR_KEYS: &str = r"^(extensions\.submodulepathconfig|submodule\..*\.gitdir)$";

/// Reads config through Git. With no file, this is everything Git can see from
/// `cwd`; with a file, only that file, without includes, which is how Git sets
/// up a repository. `Ok(None)` means the key is absent. A lookup that fails
/// any other way, or prints text that cannot be decoded, is an error, so a
/// caller can refuse rather than read it as "no setting".
fn config_lookup(cwd: &Path, file: Option<&Path>, lookup: &[&str]) -> Result<Option<String>, ()> {
    let mut args = vec!["config"];
    if let Some(file) = file {
        args.extend(["--file", file.to_str().ok_or(())?]);
    }
    args.extend(lookup);
    let output = crate::git_command::run(cwd, &args).map_err(|_| ())?;
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(None);
    }
    if !output.status.success() {
        return Err(());
    }
    String::from_utf8(output.stdout).map(Some).map_err(|_| ())
}

/// True when config keeps refs, or a submodule's Git directory, somewhere the
/// other checks cannot vouch for. Git reads ref storage from the repository
/// config alone, so a later value from an include or a worktree config must
/// not mask an earlier one: every value has to be a bare format name. The
/// settings that relocate a submodule's Git directory are refused outright.
fn config_leaves_git_dir(cwd: &Path, file: Option<&Path>) -> bool {
    let storage = config_lookup(cwd, file, &["--get-all", "extensions.refStorage"]);
    let submodules = config_lookup(cwd, file, &["--get-regexp", SUBMODULE_GIT_DIR_KEYS]);
    let (Ok(formats), Ok(None)) = (storage, submodules) else {
        return true;
    };
    formats.is_some_and(|formats| formats.lines().any(redirects_ref_storage))
}

/// True when a config file inside a Git directory fails `config_leaves_git_dir`
/// or cannot be read. Files that never mention the settings are passed without
/// starting Git; the rest are parsed by Git itself, so comments, quoting and
/// continuation lines mean what Git takes them to mean.
fn config_file_leaves_git_dir(git_dir: &Path, config: &Path) -> bool {
    let Ok(bytes) = std::fs::read(config) else {
        return true;
    };
    let bytes = bytes.to_ascii_lowercase();
    let mentions = |word: &[u8]| bytes.windows(word.len()).any(|window| window == word);
    (mentions(b"refstorage") || mentions(b"submodulepathconfig") || mentions(b"gitdir"))
        && config_leaves_git_dir(git_dir, Some(config))
}

/// True when a NUL-separated list of tracked paths holds an absolute path or
/// one with a `..` component.
fn names_outside_path(paths: &[u8]) -> bool {
    // A backslash separates only on Windows; elsewhere it is part of a name.
    let separator = |byte: &u8| *byte == b'/' || (cfg!(windows) && *byte == b'\\');
    paths.split(|byte| *byte == 0).any(|path| {
        path.first().is_some_and(separator)
            // A drive letter. Elsewhere a colon is an ordinary character.
            || (cfg!(windows) && path.get(1) == Some(&b':'))
            || path.split(separator).any(|part| part == b"..")
    })
}

/// True unless the ref storage setting is a bare format name. Anything else,
/// such as `files:///other/.git`, can keep this project's refs elsewhere.
fn redirects_ref_storage(format: &str) -> bool {
    let format = format.trim();
    !format.eq_ignore_ascii_case("files") && !format.eq_ignore_ascii_case("reftable")
}

/// True when anything in a Git directory is a symbolic link or cannot be
/// inspected, or when a config file in it (a submodule's included) keeps refs
/// elsewhere. Three places at the top of the directory are exempt. `hooks` is
/// not looked at: people link hooks to scripts in their checkout and Git never
/// writes through them. A real `lfs` directory and the loose object folders
/// are not descended: nothing Git reads as refs, config or worktree records
/// lives there. The exemptions stop at the top. Submodule Git directories
/// under `modules` take their names from the repository, so a folder called
/// `hooks` there can be a whole Git directory and is walked like any other.
/// Links are never followed, so the walk always ends.
fn has_linked_metadata(git_dir: &Path) -> bool {
    #[derive(Clone, Copy, PartialEq)]
    enum Place {
        /// The top of the Git directory.
        Root,
        /// `objects` directly under the top.
        Objects,
        /// The top `refs` and `logs` and everything in them: refs and reflogs
        /// named by branches, never Git config.
        Refs,
        Other,
    }
    let named = |name: &std::ffi::OsStr, expected: &str| {
        name.to_str()
            .is_some_and(|name| name.eq_ignore_ascii_case(expected))
    };
    // The flag is true below any directory named `refs`, where every file is a ref.
    let mut pending = vec![(git_dir.to_path_buf(), Place::Root, false)];
    while let Some((directory, place, in_refs)) = pending.pop() {
        // An unreadable directory could hide a link that Git would still follow.
        let Ok(entries) = std::fs::read_dir(&directory) else {
            return true;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                return true;
            };
            let name = entry.file_name();
            if place == Place::Root && named(&name, "hooks") {
                continue;
            }
            let Ok(kind) = entry.file_type() else {
                return true;
            };
            if kind.is_symlink() {
                return true;
            }
            // Git's file-system monitor keeps a socket here. A pipe, socket or
            // device is never opened: reading one can hang.
            if !kind.is_dir() && !kind.is_file() {
                continue;
            }
            if !kind.is_dir() {
                // The top config is checked through Git; this covers submodules too.
                if place != Place::Refs
                    && (named(&name, "config") || named(&name, "config.worktree"))
                    && config_file_leaves_git_dir(git_dir, &entry.path())
                {
                    return true;
                }
                // The top `commondir` is checked through Git. Below it, only a
                // worktree record has one, and it always names the top.
                if place == Place::Other
                    && named(&name, "commondir")
                    && std::fs::read_to_string(entry.path()).map_or(true, |common| {
                        common.trim_end_matches(['\r', '\n']) != "../.."
                    })
                {
                    return true;
                }
                // A reftable stack lists its tables by name. A path in the list
                // would be another repository's table, which Git later deletes.
                if place != Place::Refs
                    && named(&name, "tables.list")
                    && std::fs::read_to_string(entry.path())
                        .map_or(true, |tables| tables.contains(['/', '\\']))
                {
                    return true;
                }
                // A worktree record names the worktree's `.git` file, which
                // `git worktree repair` rewrites.
                if place == Place::Other
                    && named(&name, "gitdir")
                    && worktree_record_is_forged(&directory, &entry.path())
                {
                    return true;
                }
                // Git reads a file as a ref when it sits under `refs` or has a
                // root ref name such as HEAD or ORIG_HEAD. Saved messages share
                // that spelling but are free text; nothing checked can point at
                // one, because every target is held to `refs/`.
                // Some file systems ignore certain characters or fold letters
                // beyond ASCII, so a name that is not plain ASCII could be the
                // file Git opens for a root ref.
                let root_ref = name.to_str().is_none_or(|name| {
                    if !name.is_ascii() {
                        return true;
                    }
                    // On a case-insensitive disk Git finds ORIG_HEAD in a file
                    // stored as `orig_head`, so its own root refs match in any case.
                    let folded = name.to_ascii_uppercase();
                    folded == "HEAD"
                        || folded.ends_with("_HEAD")
                        || matches!(
                            folded.as_str(),
                            "AUTO_MERGE"
                                | "BISECT_EXPECTED_REV"
                                | "NOTES_MERGE_PARTIAL"
                                | "NOTES_MERGE_REF"
                                | "MERGE_AUTOSTASH"
                        )
                        || (!name.ends_with("MSG")
                            && name.bytes().all(|byte| {
                                byte.is_ascii_uppercase() || matches!(byte, b'_' | b'-')
                            }))
                });
                if (in_refs || root_ref) && symbolic_ref_escapes(&entry.path()) {
                    return true;
                }
                continue;
            }
            if place == Place::Root && named(&name, "lfs") {
                continue;
            }
            let next = match place {
                Place::Root if named(&name, "objects") => Place::Objects,
                Place::Objects if !named(&name, "info") && !named(&name, "pack") => continue,
                Place::Root if named(&name, "refs") || named(&name, "logs") => Place::Refs,
                Place::Refs => Place::Refs,
                _ => Place::Other,
            };
            pending.push((entry.path(), next, in_refs || named(&name, "refs")));
        }
    }
    false
}

/// True when a file is a symbolic ref that Git could resolve outside the
/// walked `refs` tree. Git resolves a loose symbolic ref as a path, so a target
/// with `..`, or one that passes through a folder the walk does not open, makes
/// a ref update write into another repository. Every symbolic ref Git writes
/// is short and names something under `refs/`; anything else is refused.
fn symbolic_ref_escapes(file: &Path) -> bool {
    use std::io::Read;
    let Ok(mut file) = std::fs::File::open(file) else {
        return true;
    };
    let mut start = [0; 4];
    match file.read(&mut start) {
        Ok(read) if &start[..read] != b"ref:" => return false,
        Ok(_) => {}
        Err(_) => return true,
    }
    let mut rest = Vec::new();
    if file.take(4097).read_to_end(&mut rest).is_err() || rest.len() > 4096 {
        return true;
    }
    let Ok(target) = std::str::from_utf8(&rest) else {
        return true;
    };
    let target = target.trim();
    !target.starts_with("refs/")
        || target.contains(|character: char| character.is_control() || character == '\\')
        || target
            .split('/')
            .any(|part| part == ".." || part.is_empty())
}

/// True when a worktree record's `gitdir` names a `.git` that is not this
/// worktree's own. A record whose folder is gone is ordinary. One whose folder
/// exists must hold a `.git` file pointing back at the record.
fn worktree_record_is_forged(record: &Path, gitdir: &Path) -> bool {
    let Ok(pointer) = std::fs::read_to_string(gitdir) else {
        return true;
    };
    let pointer = pointer.trim_end_matches(['\r', '\n']);
    // Git stops reading the path at a NUL; nothing ordinary holds a control character.
    if pointer.contains(|character: char| character.is_control()) {
        return true;
    }
    let dot_git = record.join(pointer);
    if !dot_git.parent().is_some_and(Path::exists) {
        return false;
    }
    let Ok(back) = std::fs::read_to_string(&dot_git) else {
        return true;
    };
    let (Some(back), Some(folder)) = (back.strip_prefix("gitdir: "), dot_git.parent()) else {
        return true;
    };
    match (
        folder
            .join(back.trim_end_matches(['\r', '\n']))
            .canonicalize(),
        record.canonicalize(),
    ) {
        (Ok(back), Ok(record)) => back != record,
        _ => true,
    }
}

fn absolute_git_dir(path: &Path) -> Result<std::path::PathBuf, String> {
    let output = git(path, &["rev-parse", "--absolute-git-dir"])?;
    Path::new(output.trim_end_matches(['\r', '\n']))
        .canonicalize()
        .map_err(|error| format!("Could not resolve the Git metadata directory: {error}"))
}

fn status_for_path(
    root: std::path::PathBuf,
    workspace_kind: &str,
    branch: String,
    is_dirty: bool,
) -> WorkspaceStatus {
    let name = root
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or("Project")
        .to_string();

    WorkspaceStatus {
        name,
        workspace_path: root.to_string_lossy().to_string(),
        workspace_kind: workspace_kind.to_string(),
        branch,
        is_dirty,
    }
}

fn git(cwd: &Path, args: &[&str]) -> Result<String, String> {
    let output = crate::git_command::run(cwd, args)
        .map_err(|error| format!("Git could not be started: {error}"))?;

    if output.status.success() {
        return String::from_utf8(output.stdout)
            .map_err(|_| "Git returned text that was not valid UTF-8.".to_string());
    }

    let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if detail.is_empty() {
        Err("Git could not inspect the selected repository.".to_string())
    } else {
        Err(detail)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::inspect_workspace;

    #[test]
    fn nonexistent_workspace_has_actionable_error() {
        let error = inspect_workspace("/path/that/cnerd/does/not/have")
            .expect_err("the path should be rejected");
        assert!(error.contains("does not exist"));
    }

    #[test]
    fn git_workspace_must_contain_the_selected_folder() {
        let root =
            std::env::temp_dir().join(format!("cnerd-worktree-root-{}", uuid::Uuid::new_v4()));
        let selected = root.join("selected");
        let other = root.join("other");
        for path in [&selected, &other] {
            fs::create_dir_all(path).unwrap();
            super::git(path, &["init"]).unwrap();
        }
        super::git(
            &selected,
            &["config", "core.worktree", other.to_str().unwrap()],
        )
        .unwrap();
        let result = inspect_workspace(selected.to_str().unwrap());
        fs::remove_dir_all(root).unwrap();
        assert_eq!(
            result.unwrap_err(),
            "The selected folder's Git configuration points outside it."
        );
    }

    #[test]
    fn git_workspace_cannot_be_widened_to_an_ancestor() {
        let root =
            std::env::temp_dir().join(format!("cnerd-worktree-ancestor-{}", uuid::Uuid::new_v4()));
        let selected = root.join("selected");
        let nested = selected.join("src");
        fs::create_dir_all(&nested).unwrap();
        super::git(&selected, &["init"]).unwrap();
        // A subfolder of a real checkout is still accepted.
        let inside = inspect_workspace(nested.to_str().unwrap()).unwrap();
        assert!(inside.workspace_path.ends_with("selected"));
        super::git(&selected, &["config", "core.worktree", "../.."]).unwrap();
        let result = inspect_workspace(selected.to_str().unwrap());
        fs::remove_dir_all(root).unwrap();
        assert_eq!(
            result.unwrap_err(),
            "The selected folder's Git configuration points outside it."
        );
    }

    #[test]
    fn checkout_identity_matches_subfolders_worktrees_and_submodules() {
        let root =
            std::env::temp_dir().join(format!("cnerd-checkout-identity-{}", uuid::Uuid::new_v4()));
        let primary = root.join("primary");
        let worktree = root.join("worktree");
        let source = root.join("source");
        for folder in [&primary, &source] {
            fs::create_dir_all(folder.join("src")).unwrap();
            super::git(folder, &["init"]).unwrap();
            fs::write(folder.join("src/notes"), "test fixture").unwrap();
            super::git(folder, &["add", "src/notes"]).unwrap();
            super::git(
                folder,
                &[
                    "-c",
                    "user.name=Forge Test",
                    "-c",
                    "user.email=test@example.invalid",
                    "-c",
                    "commit.gpgsign=false",
                    "commit",
                    "-m",
                    "Test fixture",
                ],
            )
            .unwrap();
        }

        super::git(
            &primary,
            &["worktree", "add", "--detach", worktree.to_str().unwrap()],
        )
        .unwrap();
        super::git(
            &primary,
            &[
                "-c",
                "protocol.file.allow=always",
                "submodule",
                "add",
                source.to_str().unwrap(),
                "dependency",
            ],
        )
        .unwrap();

        for expected in [&primary, &worktree, &primary.join("dependency")] {
            let selected = expected.join("src");
            assert!(super::shares_checkout_root(&selected, expected).unwrap());
            let inspected = inspect_workspace(selected.to_str().unwrap()).unwrap();
            assert_eq!(
                std::path::Path::new(&inspected.workspace_path),
                expected.canonicalize().unwrap()
            );
        }
        assert!(!super::shares_checkout_root(&primary.join("dependency"), &primary).unwrap());

        // A `.git` file naming another repository's Git directory is refused.
        // Git cannot read the verbatim (`\\?\`) form Windows canonical paths take.
        let primary_git = dunce::simplified(&primary.canonicalize().unwrap()).join(".git");
        for target in [primary_git.clone(), primary_git.join("worktrees/worktree")] {
            let borrowed = root.join("borrowed");
            fs::create_dir_all(&borrowed).unwrap();
            fs::write(
                borrowed.join(".git"),
                format!("gitdir: {}\n", target.display()),
            )
            .unwrap();
            let result = inspect_workspace(borrowed.to_str().unwrap());
            fs::remove_dir_all(&borrowed).unwrap();
            assert_eq!(
                result.unwrap_err(),
                "The selected folder's Git configuration points outside it.",
                "{target:?}"
            );
        }

        // A `commondir` file naming another repository is refused, whether the
        // Git directory is `.git` itself or one a `.git` file points at.
        let borrowed = root.join("borrowed-common");
        fs::create_dir_all(borrowed.join(".git")).unwrap();
        fs::write(borrowed.join(".git/HEAD"), "ref: refs/heads/evil\n").unwrap();
        fs::write(
            borrowed.join(".git/commondir"),
            format!("{}\n", primary_git.display()),
        )
        .unwrap();
        let result = inspect_workspace(borrowed.to_str().unwrap());
        assert_eq!(
            result.unwrap_err(),
            "The selected folder's Git configuration points outside it."
        );

        // Links inside an in-place Git directory are refused too.
        #[cfg(unix)]
        {
            let linked = root.join("linked-contents");
            fs::create_dir_all(linked.join(".git")).unwrap();
            fs::write(linked.join(".git/HEAD"), "ref: refs/heads/evil\n").unwrap();
            fs::write(
                linked.join(".git/config"),
                "[core]\n\trepositoryformatversion = 0\n",
            )
            .unwrap();
            for name in ["refs", "objects"] {
                std::os::unix::fs::symlink(primary_git.join(name), linked.join(".git").join(name))
                    .unwrap();
            }
            let result = inspect_workspace(linked.to_str().unwrap());
            assert_eq!(
                result.unwrap_err(),
                "The selected folder's Git configuration points outside it."
            );

            // A link deep under refs or logs is found however many refs exist.
            let deep = root.join("deep-link");
            fs::create_dir_all(&deep).unwrap();
            super::git(&deep, &["init"]).unwrap();
            for namespace in [
                "refs/heads/a",
                "logs/refs",
                "reftable",
                "worktrees",
                "objects/pack",
            ] {
                let directory = deep.join(".git").join(namespace);
                fs::create_dir_all(&directory).unwrap();
                let link = directory.join("link");
                std::os::unix::fs::symlink(primary_git.join("refs/heads"), &link).unwrap();
                assert!(
                    super::has_linked_metadata(&deep.join(".git")),
                    "{namespace}"
                );
                fs::remove_file(link).unwrap();
            }
            // An unreadable directory is refused, not skipped.
            {
                use std::os::unix::fs::PermissionsExt;
                let refs = deep.join(".git/refs");
                fs::set_permissions(&refs, fs::Permissions::from_mode(0o111)).unwrap();
                // Root can read any directory, so the case only means something otherwise.
                let unreadable = fs::read_dir(&refs).is_err();
                let refused = super::has_linked_metadata(&deep.join(".git"));
                fs::set_permissions(&refs, fs::Permissions::from_mode(0o755)).unwrap();
                assert!(refused || !unreadable);
            }
            // Submodule names come from the repository, so a Git directory can be
            // called `hooks`, `lfs` or sit under `objects`. None of those is exempt
            // below the top, with or without a planted HEAD beside it.
            let vendor = deep.join(".git/modules/vendor");
            fs::create_dir_all(&vendor).unwrap();
            fs::write(vendor.join("HEAD"), "ref: refs/heads/main\n").unwrap();
            for hidden in ["hooks", "lfs", "objects/sub"] {
                let hidden = vendor.join(hidden);
                fs::create_dir_all(&hidden).unwrap();
                assert!(!super::has_linked_metadata(&deep.join(".git")));
                std::os::unix::fs::symlink(primary_git.join("config"), hidden.join("config"))
                    .unwrap();
                assert!(super::has_linked_metadata(&deep.join(".git")));
                fs::remove_file(hidden.join("config")).unwrap();
            }
            std::os::unix::fs::symlink(&primary_git, vendor.join("hooks/nested")).unwrap();
            assert!(super::has_linked_metadata(&deep.join(".git")));
            fs::remove_dir_all(deep.join(".git/modules")).unwrap();
            // At the top, a linked `lfs` is refused and a real one is not opened.
            std::os::unix::fs::symlink(&primary_git, deep.join(".git/lfs")).unwrap();
            assert!(super::has_linked_metadata(&deep.join(".git")));
            fs::remove_file(deep.join(".git/lfs")).unwrap();
            fs::create_dir_all(deep.join(".git/LFS/objects")).unwrap();
            std::os::unix::fs::symlink(&primary_git, deep.join(".git/LFS/objects/aa")).unwrap();
            assert!(!super::has_linked_metadata(&deep.join(".git")));
            // A hook linked to a script in the checkout is ordinary.
            fs::create_dir_all(deep.join(".git/hooks")).unwrap();
            std::os::unix::fs::symlink(deep.join("pre-commit"), deep.join(".git/hooks/pre-commit"))
                .unwrap();
            assert!(!super::has_linked_metadata(&deep.join(".git")));
        }

        // Ref storage that names another repository is refused, directly or
        // through an included config file.
        assert!(!super::redirects_ref_storage("files\n"));
        assert!(!super::redirects_ref_storage("reftable"));
        assert!(super::redirects_ref_storage("files:///elsewhere/.git"));
        assert!(super::redirects_ref_storage(""));
        // Paths go into config files unescaped here, which Windows paths cannot do.
        #[cfg(unix)]
        {
            let stored = root.join("stored");
            fs::create_dir_all(&stored).unwrap();
            super::git(&stored, &["init", "-q"]).unwrap();
            let stored = stored.canonicalize().unwrap();
            // Git older than 2.54 rejects the setting outright, which also refuses.
            let refused =
                |project: &std::path::Path| !super::owns_git_dir(project).unwrap_or(false);
            assert!(super::owns_git_dir(&stored).unwrap());
            // Git honours extensions only at repository format version 1.
            let plain_config = fs::read_to_string(stored.join(".git/config"))
                .unwrap()
                .replace("repositoryformatversion = 0", "repositoryformatversion = 1");
            let redirect = format!(
                "[extensions]\n\trefStorage = files://{}\n",
                primary_git.display()
            );
            fs::write(stored.join("redirect.config"), &redirect).unwrap();
            fs::write(
                stored.join("plain.config"),
                "[extensions]\n\trefStorage = files\n",
            )
            .unwrap();
            // The redirect arrives through an include.
            fs::write(
                stored.join(".git/config"),
                format!("{plain_config}[include]\n\tpath = ../redirect.config\n"),
            )
            .unwrap();
            assert!(refused(&stored));
            // The redirect is in the repository config and an include hides it.
            fs::write(
                stored.join(".git/config"),
                format!("{plain_config}{redirect}[include]\n\tpath = ../plain.config\n"),
            )
            .unwrap();
            assert!(refused(&stored));
            // A worktree config hides it.
            fs::write(
                stored.join(".git/config"),
                format!("{plain_config}{redirect}\tworktreeConfig = true\n"),
            )
            .unwrap();
            fs::write(
                stored.join(".git/config.worktree"),
                "[extensions]\n\trefStorage = files\n",
            )
            .unwrap();
            assert!(refused(&stored));
            fs::remove_file(stored.join(".git/config.worktree")).unwrap();
            // An included value that is not text must not make the lookup look empty.
            fs::write(
                stored.join("plain.config"),
                b"[extensions]\n\trefStorage = \"\xff\"\n",
            )
            .unwrap();
            fs::write(
                stored.join(".git/config"),
                format!("{plain_config}{redirect}[include]\n\tpath = ../plain.config\n"),
            )
            .unwrap();
            assert!(super::config_leaves_git_dir(&stored, None));
            assert!(refused(&stored));
            // A submodule's Git directory is held to the same rule, with no link in it.
            fs::write(stored.join(".git/config"), &plain_config).unwrap();
            assert!(!super::config_leaves_git_dir(&stored, None));
            assert!(super::owns_git_dir(&stored).unwrap());
            let module = stored.join(".git/modules/vendor");
            fs::create_dir_all(&module).unwrap();
            fs::write(
                module.join("config"),
                "[extensions]\n\trefStorage = reftable\n",
            )
            .unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
            fs::write(module.join("config"), format!("{plain_config}{redirect}")).unwrap();
            assert!(refused(&stored));
            assert!(super::config_file_leaves_git_dir(
                &stored.join(".git"),
                &module.join("config")
            ));
            assert!(super::has_linked_metadata(&stored.join(".git")));
            fs::write(
                module.join("config"),
                "[extensions] REFSTORAGE = \"files://\\\n/elsewhere\"\n",
            )
            .unwrap();
            assert!(refused(&stored));
            assert!(super::has_linked_metadata(&stored.join(".git")));
            // Git ends a value at a comment or a NUL; the check must read it the same way.
            for tail in [" # =files", ";=files", "\0 = files"] {
                fs::write(
                    module.join("config"),
                    format!("{plain_config}{}{tail}\n", redirect.trim_end()),
                )
                .unwrap();
                assert!(refused(&stored));
                assert!(super::has_linked_metadata(&stored.join(".git")));
            }
            // A submodule's Git directory may not borrow another repository either,
            // nor a Git directory hidden in a place the walk does not open.
            fs::write(module.join("config"), &plain_config).unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
            fs::write(
                module.join("commondir"),
                format!("{}\n", primary_git.display()),
            )
            .unwrap();
            assert!(refused(&stored));
            assert!(super::has_linked_metadata(&stored.join(".git")));
            fs::write(module.join("commondir"), "../../lfs/x\n").unwrap();
            assert!(super::has_linked_metadata(&stored.join(".git")));
            fs::write(module.join("commondir"), " ../..\n").unwrap();
            assert!(refused(&stored));
            fs::write(module.join("commondir"), "../..\n").unwrap();
            assert!(!super::has_linked_metadata(&stored.join(".git")));
            assert!(super::owns_git_dir(&stored).unwrap());
            // An index entry may not name a path outside the checkout.
            assert!(!super::names_outside_path(b"src/a..b.rs\0docs/..hidden\0"));
            assert!(super::names_outside_path(b"src/a.rs\0../elsewhere/f\0"));
            assert!(super::names_outside_path(b"/etc/passwd\0"));
            assert_eq!(super::names_outside_path(b"a:b\0"), cfg!(windows));
            let mut index = b"DIRC\0\0\0\x02\0\0\0\x01".to_vec();
            index.extend([0; 24]);
            index.extend(0o100644u32.to_be_bytes());
            index.extend([0; 12]);
            index.extend([0x11; 20]);
            let name = b"../elsewhere/f";
            index.extend((name.len() as u16).to_be_bytes());
            index.extend(name);
            index.extend(vec![0; 8 - (62 + name.len()) % 8]);
            index.extend([0; 20]);
            fs::write(stored.join(".git/index"), index).unwrap();
            assert!(refused(&stored));
            fs::remove_file(stored.join(".git/index")).unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
            // A symbolic ref may not climb out of the Git directory.
            fs::create_dir_all(stored.join(".git/refs/remotes/origin")).unwrap();
            let symbolic = stored.join(".git/refs/remotes/origin/HEAD");
            fs::write(&symbolic, "ref: refs/remotes/origin/main\n").unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
            fs::write(
                &symbolic,
                "ref: refs/heads/../../../../elsewhere/.git/refs/heads/main\n",
            )
            .unwrap();
            assert!(refused(&stored));
            // Padding does not hide it, and a target has to stay under `refs/`.
            fs::write(
                &symbolic,
                format!(
                    "ref: refs/heads/../../x/.git/refs/heads/main{}\n",
                    " ".repeat(5000)
                ),
            )
            .unwrap();
            assert!(refused(&stored));
            for target in [
                "hooks/esc/main",
                "refs/heads/main\0x",
                "/elsewhere/refs/heads/main",
            ] {
                fs::write(&symbolic, format!("ref: {target}\n")).unwrap();
                assert!(refused(&stored));
            }
            fs::remove_file(&symbolic).unwrap();
            // A ref is checked whatever it is called; free text elsewhere is not.
            fs::create_dir_all(stored.join(".git/refs/heads")).unwrap();
            fs::write(
                stored.join(".git/refs/heads/commit-msg"),
                "ref: hooks/planted\n",
            )
            .unwrap();
            assert!(refused(&stored));
            fs::remove_file(stored.join(".git/refs/heads/commit-msg")).unwrap();
            fs::create_dir_all(stored.join(".git/rebase-merge")).unwrap();
            fs::write(
                stored.join(".git/rebase-merge/message"),
                "ref: simplify a\n",
            )
            .unwrap();
            fs::write(stored.join(".git/description"), "ref: notes\n").unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
            for name in ["ORIG_HEAD", "orig_head", "Auto_Merge", "ORIG_HEAD\u{200c}"] {
                fs::write(stored.join(".git").join(name), "ref: hooks/planted\n").unwrap();
                assert!(refused(&stored));
                fs::remove_file(stored.join(".git").join(name)).unwrap();
            }
            assert_eq!(super::names_outside_path(b"a\\..\\b\0"), cfg!(windows));
            // A saved commit message may start with anything.
            fs::write(stored.join(".git/COMMIT_EDITMSG"), "ref: see ../notes\n").unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
            // A branch may be called `tables.list`.
            fs::create_dir_all(stored.join(".git/logs/refs/heads")).unwrap();
            fs::write(
                stored.join(".git/logs/refs/heads/tables.list"),
                "0 1 A <a@b> 0 +0000\tbranch: Created from origin/main\n",
            )
            .unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
            // Refs may be called anything, including `commondir`.
            fs::create_dir_all(stored.join(".git/refs/heads")).unwrap();
            fs::write(
                stored.join(".git/refs/heads/commondir"),
                format!("{}\n", "0".repeat(40)),
            )
            .unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
            fs::remove_file(stored.join(".git/refs/heads/commondir")).unwrap();
            // A worktree record may be stale, but may not claim another `.git`.
            let record = stored.join(".git/worktrees/gone");
            fs::create_dir_all(&record).unwrap();
            fs::write(record.join("commondir"), "../..\n").unwrap();
            fs::write(record.join("gitdir"), "/nowhere/at-all/.git\n").unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
            fs::write(
                record.join("gitdir"),
                format!("{}\n", root.join("worktree/.git").display()),
            )
            .unwrap();
            assert!(refused(&stored));
            fs::write(
                record.join("gitdir"),
                format!("{}\n", primary_git.display()),
            )
            .unwrap();
            assert!(refused(&stored));
            fs::write(
                record.join("gitdir"),
                format!("{}\0/nowhere/.git\n", root.join("worktree").display()),
            )
            .unwrap();
            assert!(refused(&stored));
            fs::remove_dir_all(stored.join(".git/worktrees")).unwrap();
            // A reftable stack may only list its own tables.
            let tables = stored.join(".git/modules/vendor/reftable");
            fs::create_dir_all(&tables).unwrap();
            fs::write(tables.join("tables.list"), "0x01-0x02-abc.ref\n").unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
            fs::write(
                tables.join("tables.list"),
                "0x01-0x02-abc.ref\n../../../elsewhere/.git/reftable/0x01-0x01-def.ref\n",
            )
            .unwrap();
            assert!(refused(&stored));
            fs::remove_dir_all(&tables).unwrap();
            // A reflog for a branch named `config` is not a config file.
            let reflog = stored.join(".git/logs/refs/heads/fix");
            fs::create_dir_all(&reflog).unwrap();
            fs::write(
                reflog.join("config"),
                "0 1 A <a@b> 0 +0000\thonour includeIf gitdir\n",
            )
            .unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
            // A submodule's Git directory may not be placed by config, at the top
            // or in a submodule's own config, whatever includes say afterwards.
            let placed = "[submodule \"Vendor\"]\n\tGitDir = .git/lfs/modules/vendor\n";
            fs::write(module.join("config"), format!("{plain_config}{placed}")).unwrap();
            assert!(refused(&stored));
            fs::write(module.join("config"), &plain_config).unwrap();
            fs::write(
                stored.join(".git/config"),
                format!("{plain_config}{placed}"),
            )
            .unwrap();
            assert!(refused(&stored));
            fs::write(
                stored.join(".git/config"),
                format!("{plain_config}[extensions]\n\tsubmodulePathConfig = false\n"),
            )
            .unwrap();
            assert!(refused(&stored));
            // An include condition that merely mentions gitdir is ordinary.
            fs::write(
                stored.join(".git/config"),
                format!("{plain_config}[includeIf \"gitdir:/nowhere/\"]\n\tpath = none\n"),
            )
            .unwrap();
            fs::write(
                module.join("config"),
                fs::read(stored.join(".git/config")).unwrap(),
            )
            .unwrap();
            assert!(super::owns_git_dir(&stored).unwrap());
        }

        // A linked worktree recorded with relative paths is still accepted.
        let relative = root.join("relative");
        super::git(
            &primary,
            &[
                "-c",
                "worktree.useRelativePaths=true",
                "worktree",
                "add",
                "--detach",
                relative.to_str().unwrap(),
            ],
        )
        .unwrap();
        let inspected = inspect_workspace(relative.to_str().unwrap()).unwrap();
        assert_eq!(
            std::path::Path::new(&inspected.workspace_path),
            relative.canonicalize().unwrap()
        );

        // An ancestor that is itself a checkout cannot be adopted through
        // `core.worktree`.
        let nested = primary.join("code/nested");
        fs::create_dir_all(&nested).unwrap();
        super::git(&nested, &["init"]).unwrap();
        super::git(&nested, &["config", "core.worktree", "../../.."]).unwrap();
        let result = inspect_workspace(nested.to_str().unwrap());
        assert_eq!(
            result.unwrap_err(),
            "The selected folder's Git configuration points outside it."
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ordinary_folder_is_a_valid_workspace() {
        let root =
            std::env::temp_dir().join(format!("cnerd-local-workspace-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture folder");

        let workspace = inspect_workspace(root.to_str().expect("utf8 fixture path"))
            .expect("inspect local folder");
        assert_eq!(workspace.workspace_kind, "folder");
        assert!(workspace.branch.is_empty());
        assert!(!workspace.is_dirty);

        fs::remove_dir_all(root).expect("remove fixture folder");
    }
}
