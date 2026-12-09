use serde_json::Value;
use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, BufReader},
    process::Command,
    sync::oneshot,
};

static SERVICE_ERRORS: std::sync::Mutex<std::collections::BTreeMap<String, String>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

pub(crate) fn service_result(service: &str, result: Result<(), String>) {
    let mut errors = SERVICE_ERRORS.lock().unwrap_or_else(|e| e.into_inner());
    match result {
        Ok(()) => {
            errors.remove(service);
        }
        Err(error) => {
            errors.insert(service.into(), diagnostic(&error));
        }
    }
}

pub(crate) fn service_errors() -> Vec<String> {
    SERVICE_ERRORS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|(name, error)| format!("{name}: {error}"))
        .collect()
}

pub(crate) const MAX_EVENT_BYTES: usize = 1024 * 1024;

pub(crate) async fn bounded_line<R: AsyncBufRead + Unpin>(
    reader: &mut R,
) -> Result<Option<String>, String> {
    let mut line = Vec::new();
    loop {
        let available = reader
            .fill_buf()
            .await
            .map_err(|e| format!("Provider stream failed: {e}"))?;
        if available.is_empty() {
            return if line.is_empty() {
                Ok(None)
            } else {
                String::from_utf8(line)
                    .map(Some)
                    .map_err(|_| "Provider returned invalid UTF-8".into())
            };
        }
        let count = available
            .iter()
            .position(|b| *b == b'\n')
            .map(|n| n + 1)
            .unwrap_or(available.len());
        if line.len().saturating_add(count) > MAX_EVENT_BYTES {
            return Err("Provider event exceeds the 1 MiB limit".into());
        }
        let ended = available[count - 1] == b'\n';
        line.extend_from_slice(&available[..count]);
        reader.consume(count);
        if ended {
            return String::from_utf8(line)
                .map(Some)
                .map_err(|_| "Provider returned invalid UTF-8".into());
        }
    }
}

pub(crate) async fn stream_process(
    command: &mut Command,
    cancel: &mut oneshot::Receiver<()>,
    duration: Duration,
    mut record: impl FnMut(Value) -> Result<(), String>,
) -> Result<(), String> {
    if !matches!(cancel.try_recv(), Err(oneshot::error::TryRecvError::Empty)) {
        return Err("Cancelled by the user.".into());
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Provider could not start: {e}"))?;
    let group = child.id();
    let stdout = child
        .stdout
        .take()
        .ok_or("Provider event stream unavailable")?;
    let stderr = child
        .stderr
        .take()
        .ok_or("Provider diagnostic stream unavailable")?;
    let drain = tokio::spawn(async move {
        let mut reader = stderr;
        let mut buffer = [0u8; 8192];
        let mut retained = Vec::new();
        while let Ok(n) = reader.read(&mut buffer).await {
            if n == 0 {
                break;
            }
            let keep = n.min(64 * 1024 - retained.len());
            retained.extend_from_slice(&buffer[..keep]);
        }
        retained
    });
    let deadline = tokio::time::Instant::now() + duration;
    let mut reader = BufReader::new(stdout);
    let result = async {
        let mut terminal=false;
        loop {
            let line = tokio::select! { biased; _=&mut *cancel=>return Err("Cancelled by the user.".into()), _=tokio::time::sleep_until(deadline)=>return Err("Provider exceeded the session duration limit.".into()), line=bounded_line(&mut reader)=>line? };
            let Some(line)=line else {break;}; if line.trim().is_empty(){continue;}
            let value: Value=serde_json::from_str(&line).map_err(|_|"Provider returned malformed JSON".to_string())?;
            if value.get("type").and_then(Value::as_str)==Some("result") {
                if terminal {return Err("Provider returned duplicate terminal results".into());}
                terminal=true;
                match value.get("is_error").and_then(Value::as_bool) {
                    Some(false) => (),
                    Some(true) => return Err("Provider reported an unsuccessful terminal result".into()),
                    None => return Err("Provider returned a malformed terminal result: is_error must be boolean".into()),
                }
            }
            record(value)?;
        }
        let status=tokio::select! { biased; _=&mut *cancel=>return Err("Cancelled by the user.".into()), _=tokio::time::sleep_until(deadline)=>return Err("Provider exceeded the session duration limit.".into()), status=child.wait()=>status.map_err(|e|format!("Provider exit failed: {e}"))? };
        if !terminal {return Err("Provider exited without a required terminal result".into());}
        if !status.success() {return Err(format!("Provider exited unsuccessfully: {status}"));}
        Ok(())
    }.await;
    let cleanup = if result.is_err() {
        // Stop descendants too; the leader may already have exited.
        let _ = crate::provider_executables::stop_tree(&mut child, group);
        tokio::time::timeout(Duration::from_secs(5), child.wait())
            .await
            .map_err(|_| "Provider child could not be reaped within five seconds".to_string())
            .and_then(|result| {
                result
                    .map(|_| ())
                    .map_err(|e| format!("Provider child cleanup failed: {e}"))
            })
    } else {
        Ok(())
    };
    // Descendants inheriting stderr cannot keep the run alive indefinitely.
    complete_drain(drain, cleanup).await?;
    result
}

async fn complete_drain<T>(
    drain: tokio::task::JoinHandle<T>,
    cleanup: Result<(), String>,
) -> Result<(), String> {
    drain.abort();
    let _ = drain.await;
    cleanup
}

pub(crate) async fn probe_process(
    command: &mut Command,
    duration: Duration,
) -> Result<std::process::Output, String> {
    async fn capture(reader: impl tokio::io::AsyncRead + Unpin) -> Result<Vec<u8>, String> {
        let mut bytes = Vec::new();
        reader
            .take(64 * 1024 + 1)
            .read_to_end(&mut bytes)
            .await
            .map_err(|e| format!("Provider authentication probe stream failed: {e}"))?;
        if bytes.len() > 64 * 1024 {
            return Err("Provider authentication probe output exceeded 64 KiB".into());
        }
        Ok(bytes)
    }
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("Provider authentication probe could not start: {e}"))?;
    let group = child.id();
    let stdout = child
        .stdout
        .take()
        .ok_or("Authentication stdout unavailable")?;
    let stderr = child
        .stderr
        .take()
        .ok_or("Authentication stderr unavailable")?;
    // The reads are local futures, not detached tasks; timeout closes both pipes.
    let result = tokio::time::timeout(duration, async {
        let (stdout, stderr, status) = tokio::try_join!(capture(stdout), capture(stderr), async {
            child
                .wait()
                .await
                .map_err(|e| format!("Authentication probe exit failed: {e}"))
        })?;
        Ok(std::process::Output {
            status,
            stdout,
            stderr,
        })
    })
    .await
    .map_err(|_| "Provider authentication status timed out".to_string())
    .and_then(|result| result);
    if result.is_err() {
        let _ = crate::provider_executables::stop_tree(&mut child, group);
        tokio::time::timeout(Duration::from_secs(5), child.wait())
            .await
            .map_err(|_| {
                "Authentication probe could not be reaped within five seconds".to_string()
            })?
            .map_err(|e| format!("Authentication probe cleanup failed: {e}"))?;
    }
    result
}

pub(crate) fn diagnostic(error: &str) -> String {
    error
        .split_whitespace()
        .map(|word| {
            if word.contains("http://")
                || word.contains("https://")
                || word.contains("sk-")
                || word.to_ascii_lowercase().contains("token=")
            {
                "[redacted]"
            } else {
                word
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(2048)
        .collect()
}

pub(crate) fn durable_event(
    result: Result<(), String>,
    event: &'static str,
    message: String,
) -> (&'static str, String, bool) {
    match result {
        Ok(()) => (event, message, true),
        Err(error) => (
            "cnerd_run_failed",
            format!(
                "History could not be saved. Close this session and check storage before retrying. {}",
                diagnostic(&error)
            ),
            false,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn bounded_stream_rejects_limit_plus_one() {
        let data = vec![b'x'; MAX_EVENT_BYTES + 1];
        let mut r = BufReader::new(data.as_slice());
        assert!(bounded_line(&mut r).await.unwrap_err().contains("limit"));
    }
    #[test]
    fn failed_persistence_cannot_produce_success_and_diagnostics_are_redacted() {
        let (event, message, durable) = durable_event(
            Err("https://host sk-secret token=abc".into()),
            "cnerd_run_completed",
            String::new(),
        );
        assert_eq!(event, "cnerd_run_failed");
        assert!(!durable);
        assert!(!message.contains("secret"));
        assert!(!message.contains("abc"));
        assert!(diagnostic(&"x".repeat(5000)).len() <= 2048);
    }
    #[cfg(unix)]
    #[tokio::test]
    async fn stopped_stream_kills_provider_descendants() {
        let marker = std::env::temp_dir().join(format!("cnerd-group-{}", uuid::Uuid::new_v4()));
        let mut c = Command::new("/bin/sh");
        crate::provider_executables::isolate(&mut c);
        c.arg("-c")
            .arg("sleep 30 & echo $! > \"$0\"; wait")
            .arg(&marker);
        let (_tx, mut rx) = oneshot::channel();
        let result = stream_process(&mut c, &mut rx, Duration::from_millis(500), |_| Ok(())).await;
        assert!(result.unwrap_err().contains("duration limit"));
        let grandchild: i32 = std::fs::read_to_string(&marker)
            .unwrap()
            .trim()
            .parse()
            .unwrap();
        std::fs::remove_file(&marker).ok();
        let mut alive = true;
        for _ in 0..100 {
            // SAFETY: signal 0 only checks that the process exists.
            if unsafe { libc::kill(grandchild, 0) } != 0 {
                alive = false;
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        assert!(!alive, "grandchild {grandchild} survived the stopped run");
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn subprocess_lifetime_covers_stderr_eof_missing_result_and_cancellation() {
        for (script, success) in [
            (
                "import sys;sys.stderr.write('x'*200000);print('{\"type\":\"result\",\"is_error\":false}')",
                true,
            ),
            ("print('{}')", false),
            ("print('{\"type\":\"result\"}')", false),
            (
                "print('{\"type\":\"result\",\"is_error\":\"true\"}')",
                false,
            ),
            ("print('{\"type\":\"result\",\"is_error\":true}')", false),
            ("import sys,time;sys.stdout.close();time.sleep(10)", false),
        ] {
            let mut c = Command::new("python3");
            c.args(["-c", script]);
            let (_tx, mut rx) = oneshot::channel();
            let began = std::time::Instant::now();
            let result =
                stream_process(&mut c, &mut rx, Duration::from_millis(300), |_| Ok(())).await;
            assert_eq!(result.is_ok(), success);
            assert!(began.elapsed() < Duration::from_secs(5));
        }
        let mut c = Command::new("python3");
        c.args(["-c", "raise Exception('must never start')"]);
        let (tx, mut rx) = oneshot::channel();
        tx.send(()).unwrap();
        assert!(
            stream_process(&mut c, &mut rx, Duration::from_secs(1), |_| Ok(()))
                .await
                .unwrap_err()
                .contains("Cancelled")
        );
    }

    #[tokio::test]
    async fn injected_reaping_error_still_aborts_and_joins_the_diagnostic_task() {
        struct OnDrop(Option<oneshot::Sender<()>>);
        impl Drop for OnDrop {
            fn drop(&mut self) {
                if let Some(sender) = self.0.take() {
                    let _ = sender.send(());
                }
            }
        }
        let (started, ready) = oneshot::channel();
        let (dropped, observed) = oneshot::channel();
        let drain = tokio::spawn(async move {
            let _guard = OnDrop(Some(dropped));
            let _ = started.send(());
            std::future::pending::<Vec<u8>>().await
        });
        ready.await.unwrap();
        assert_eq!(
            complete_drain(drain, Err("injected reaping failure".into()))
                .await
                .unwrap_err(),
            "injected reaping failure"
        );
        tokio::time::timeout(Duration::from_secs(1), observed)
            .await
            .unwrap()
            .unwrap();
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn authentication_probe_bounds_both_streams_and_reaps_timed_out_process() {
        let path = std::env::temp_dir().join(format!("cnerd-probe-{}.pid", uuid::Uuid::new_v4()));
        let mut command = Command::new("python3");
        command
            .args([
                "-c",
                "import os,sys,time;open(sys.argv[1],'w').write(str(os.getpid()));time.sleep(10)",
            ])
            .arg(&path);
        assert!(
            probe_process(&mut command, Duration::from_millis(400))
                .await
                .unwrap_err()
                .contains("timed out")
        );
        let pid: i32 = std::fs::read_to_string(&path).unwrap().parse().unwrap();
        assert_eq!(
            unsafe { libc::kill(pid, 0) },
            -1,
            "Timed-out authentication process survived"
        );
        let _ = std::fs::remove_file(path);
        for stream in ["stdout", "stderr"] {
            let mut command = Command::new("python3");
            command.args(["-c", &format!("import sys;sys.{stream}.write('x'*200000)")]);
            assert!(
                probe_process(&mut command, Duration::from_secs(2))
                    .await
                    .unwrap_err()
                    .contains("64 KiB")
            );
        }
        let mut command = Command::new("python3");
        command.args(["-c", "print('{\"loggedIn\":true}')"]);
        assert_eq!(
            serde_json::from_slice::<Value>(
                &probe_process(&mut command, Duration::from_secs(2))
                    .await
                    .unwrap()
                    .stdout
            )
            .unwrap()["loggedIn"],
            true
        );
    }
}
