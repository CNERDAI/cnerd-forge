use std::{
    ffi::{OsStr, OsString},
    path::{Path, PathBuf},
};

pub(crate) fn candidates(command: &OsStr, path: Option<&OsStr>) -> Vec<PathBuf> {
    let extensions = std::env::var("PATHEXT").unwrap_or_else(|_| ".EXE;.COM;.CMD;.BAT".into());
    std::env::split_paths(path.unwrap_or(OsStr::new("")))
        .filter(|p| !p.as_os_str().is_empty())
        .flat_map(|directory| variants(&directory.join(command), cfg!(windows), &extensions))
        .collect()
}

fn variants(path: &Path, windows: bool, extensions: &str) -> Vec<PathBuf> {
    if !windows || path.extension().is_some() {
        return vec![path.to_path_buf()];
    }
    let mut result = Vec::new();
    for extension in extensions.split(';').map(str::to_ascii_lowercase) {
        if !matches!(extension.as_str(), ".exe" | ".com" | ".cmd" | ".bat") {
            continue;
        }
        let mut value: OsString = path.as_os_str().into();
        value.push(extension);
        result.push(PathBuf::from(value));
    }
    result
}

pub(crate) fn resolve(
    name: &str,
    configured: Option<&OsStr>,
    path: Option<&OsStr>,
    fallbacks: Vec<PathBuf>,
    executable: impl Fn(&Path) -> bool,
) -> Result<PathBuf, String> {
    let choices = if let Some(configured) = configured {
        let file = PathBuf::from(configured);
        if file.components().count() == 1 {
            candidates(configured, path)
        } else {
            variants(
                &file,
                cfg!(windows),
                &std::env::var("PATHEXT").unwrap_or_else(|_| ".exe;.com;.cmd;.bat".into()),
            )
        }
    } else {
        let mut paths = candidates(OsStr::new(name), path);
        #[cfg(windows)]
        if let Some(roaming) = dirs::data_dir() {
            paths.extend(variants(
                &roaming.join("npm").join(name),
                true,
                ".exe;.cmd;.bat",
            ));
        }
        paths.extend(
            fallbacks
                .into_iter()
                .flat_map(|file| variants(&file, cfg!(windows), ".exe;.com;.cmd;.bat")),
        );
        paths
    };
    choices.into_iter().find(|file|executable(file)).ok_or_else(|| if configured.is_some() {format!("The explicit {name} override does not resolve to a supported executable. Correct it or remove it; no fallback was selected.")} else {format!("{name} CLI was not found in PATH or supported installation directories.")})
}

// Run supported npm shims via node.exe and their known entry point. Never pass
// paths or task text through cmd.exe, PowerShell or a concatenated shell string.
pub(crate) fn command(executable: &Path) -> Result<tokio::process::Command, String> {
    #[cfg(windows)]
    if executable.extension().is_some_and(|ext| {
        ext.to_string_lossy().eq_ignore_ascii_case("cmd")
            || ext.to_string_lossy().eq_ignore_ascii_case("bat")
    }) {
        let name = executable
            .file_stem()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        let relative = match name.as_str() {
            "codex" => "node_modules/@openai/codex/bin/codex.js",
            "claude" => "node_modules/@anthropic-ai/claude-code/cli.js",
            _ => {
                return Err(
                    "Unsupported command shim. Configure a native executable instead.".into(),
                );
            }
        };
        let directory = executable
            .parent()
            .ok_or("Provider shim has no parent directory")?;
        let entry = directory.join(relative);
        if !entry.is_file() {
            return Err("The npm provider shim has no supported entry point. Reinstall the CLI or configure its native executable.".into());
        }
        let node = std::iter::once(directory.join("node.exe"))
            .chain(candidates(
                OsStr::new("node.exe"),
                std::env::var_os("PATH").as_deref(),
            ))
            .find(|p| p.is_file())
            .ok_or("Node.js is required for this npm provider shim")?;
        let mut command = tokio::process::Command::new(node);
        command.arg(entry);
        isolate(&mut command);
        return Ok(command);
    }
    let mut command = tokio::process::Command::new(executable);
    isolate(&mut command);
    Ok(command)
}

/// Applies the spawn policy shared by every provider process: no console window
/// on Windows, and a dedicated process group on Unix so the provider and the
/// processes it starts (dev servers, test runs) can be stopped together.
pub(crate) fn isolate(command: &mut tokio::process::Command) {
    #[cfg(unix)]
    command.process_group(0);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    #[cfg(not(any(unix, windows)))]
    let _ = command;
}

#[cfg(windows)]
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Stops the provider and the processes it started, then the direct child. On Unix
/// the group id equals the pid because `isolate` made the provider a group leader.
/// On Windows there is no group signal; `taskkill /T` walks the tree from the live
/// child instead (a kill-on-close Job Object would need a Windows API crate that is
/// not a direct dependency).
pub(crate) fn kill_tree(child: &mut tokio::process::Child) -> std::io::Result<()> {
    let group = child.id();
    stop_tree(child, group)
}

/// `kill_tree` for callers that recorded the group id at spawn time, so descendants
/// are still signalled on Unix after the leader has been reaped.
pub(crate) fn stop_tree(
    child: &mut tokio::process::Child,
    group: Option<u32>,
) -> std::io::Result<()> {
    signal_group(group);
    // `Child::id` is None once the child has been reaped. While it is Some, the Child
    // holds an open process handle, so Windows cannot reuse the pid for another process.
    #[cfg(windows)]
    if let Some(pid) = child.id() {
        windows_taskkill_tree(pid, std::time::Duration::from_secs(3));
    }
    child.start_kill()
}

/// `Child::kill` for a provider: stops the process group, then reaps the child.
pub(crate) async fn kill_tree_and_wait(child: &mut tokio::process::Child) -> std::io::Result<()> {
    kill_tree(child)?;
    child.wait().await.map(|_| ())
}

/// Arguments for `taskkill.exe` that force-stop `pid` and every process it started.
#[cfg_attr(not(windows), allow(dead_code))]
fn taskkill_tree_args(pid: u32) -> [String; 4] {
    ["/T".into(), "/F".into(), "/PID".into(), pid.to_string()]
}

/// Runs `taskkill /T /F /PID <pid>` without a console window. Bounded: a hung
/// taskkill is itself killed after `limit` so shutdown cannot block on it. Failures
/// are ignored; the caller still kills the direct child.
#[cfg(windows)]
fn windows_taskkill_tree(pid: u32, limit: std::time::Duration) {
    use std::os::windows::process::CommandExt;
    let system = std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join("System32").join("taskkill.exe"))
        .filter(|path| path.is_file())
        .unwrap_or_else(|| PathBuf::from("taskkill.exe"));
    let Ok(mut taskkill) = std::process::Command::new(system)
        .args(taskkill_tree_args(pid))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    else {
        return;
    };
    let deadline = std::time::Instant::now() + limit;
    loop {
        match taskkill.try_wait() {
            Ok(Some(_)) | Err(_) => return,
            Ok(None) if std::time::Instant::now() >= deadline => {
                let _ = taskkill.kill();
                let _ = taskkill.wait();
                return;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
}

/// Kills the process group led by `pid`, if any. Safe to call after the leader has
/// exited: a group id is not reused while any member of that group is alive.
pub(crate) fn signal_group(pid: Option<u32>) {
    #[cfg(unix)]
    if let Some(pid) = pid
        .and_then(|pid| i32::try_from(pid).ok())
        .filter(|pid| *pid > 1)
    {
        // SAFETY: kill(2) with a negative pid only sends a signal; it has no memory effects.
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
    #[cfg(not(unix))]
    let _ = pid;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[tokio::test]
    async fn kill_tree_stops_grandchildren_in_the_provider_group() {
        let mut command = tokio::process::Command::new("/bin/sh");
        isolate(&mut command);
        // The shell starts a long-lived grandchild and reports its pid.
        let mut child = command
            .args(["-c", "sleep 30 & echo $!; wait"])
            .stdout(std::process::Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let pid = child.id().unwrap() as i32;
        // SAFETY: getpgid only reads process metadata.
        assert_eq!(unsafe { libc::getpgid(pid) }, pid);
        let mut line = String::new();
        use tokio::io::AsyncBufReadExt;
        tokio::io::BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .await
            .unwrap();
        let grandchild: i32 = line.trim().parse().unwrap();
        kill_tree(&mut child).unwrap();
        child.wait().await.unwrap();
        let mut alive = true;
        for _ in 0..100 {
            // SAFETY: signal 0 only checks existence. A killed child of the reaped shell
            // is reparented to init and reaped there.
            if unsafe { libc::kill(grandchild, 0) } != 0 {
                alive = false;
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(20)).await;
        }
        assert!(!alive, "grandchild {grandchild} survived the group kill");
    }
    #[test]
    fn taskkill_stops_the_whole_tree_by_pid() {
        assert_eq!(taskkill_tree_args(4242), ["/T", "/F", "/PID", "4242"]);
    }

    #[test]
    fn windows_extensions_and_paths_preserve_spaces_unicode_and_override_precedence() {
        let files = variants(
            Path::new("C:/User Name/日本語/codex"),
            true,
            ".EXE;.CMD;.PS1;.BAT",
        );
        assert_eq!(files.len(), 3);
        assert!(files[0].to_string_lossy().ends_with("codex.exe"));
        assert!(files[1].to_string_lossy().contains("日本語"));
        assert!(
            resolve(
                "codex",
                Some(OsStr::new("/missing/explicit")),
                None,
                vec![PathBuf::from("/working/fallback")],
                |p| p == Path::new("/working/fallback")
            )
            .is_err()
        );
        assert_eq!(
            variants(Path::new("/unix/codex"), false, ".EXE"),
            vec![PathBuf::from("/unix/codex")]
        );
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn npm_shim_preserves_arguments_without_shell_interpretation() {
        let root =
            std::env::temp_dir().join(format!("cnerd provider 日本語 {}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("node_modules/@openai/codex/bin")).unwrap();
        let shim = root.join("codex.cmd");
        std::fs::write(&shim, "must not execute this shell shim").unwrap();
        std::fs::write(
            root.join("node_modules/@openai/codex/bin/codex.js"),
            "console.log(JSON.stringify(process.argv.slice(2)))",
        )
        .unwrap();
        let arguments = ["spaces in task", "日本語", "&|%PATH%!<>^"];
        let result = command(&shim)
            .unwrap()
            .args(arguments)
            .output()
            .await
            .unwrap();
        assert!(result.status.success());
        assert_eq!(
            serde_json::from_slice::<Vec<String>>(&result.stdout).unwrap(),
            arguments
        );
        assert_eq!(
            resolve("codex", Some(shim.as_os_str()), None, vec![], |p| p
                .is_file())
            .unwrap(),
            shim
        );
        std::fs::remove_dir_all(root).unwrap();
    }
}
