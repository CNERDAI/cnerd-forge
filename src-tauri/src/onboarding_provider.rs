//! Packet-only provider boundary. No project cwd, history, skills or MCP configuration.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    sync::watch,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Finding {
    pub id: String,
    pub severity: String,
    pub detail: String,
    pub correction: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Response {
    pub body: String,
    pub findings: Vec<Finding>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub thread_id: String,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub provider_version: String,
    pub response: Response,
}

pub fn schema() -> Value {
    serde_json::json!({"type":"object","properties":{
        "body":{"type":"string"},"findings":{"type":"array","items":{"type":"object","properties":{
            "id":{"type":"string"},"severity":{"type":"string","enum":["minor","major","blocker"]},
            "detail":{"type":"string"},"correction":{"type":"string"}},
            "required":["id","severity","detail","correction"],"additionalProperties":false}}},
        "required":["body","findings"],"additionalProperties":false})
}

// The flags and disabled features below were validated against codex-cli
// 0.155.1 and rechecked against the 0.166.0 feature list. Older or unparseable
// versions fail closed. On newer versions `--strict-config`, the read-only
// sandbox and the event-stream guard in `request_using` remain the boundary.
const MINIMUM_CODEX_CLI: (u64, u64, u64) = (0, 155, 1);

/// Accepts only a plain `codex-cli MAJOR.MINOR.PATCH` at or above the minimum.
pub fn supported_version(output: &str) -> bool {
    let Some(version) = output.strip_prefix("codex-cli ") else {
        return false;
    };
    let mut parts = version.split('.').map(|part| {
        if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        part.parse::<u64>().ok()
    });
    let (Some(Some(major)), Some(Some(minor)), Some(Some(patch)), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    (major, minor, patch) >= MINIMUM_CODEX_CLI
}

const DISABLED: &[&str] = &[
    "shell_tool",
    "unified_exec",
    "apply_patch_freeform",
    "multi_agent",
    "multi_agent_v2",
    "apps",
    "plugins",
    "remote_plugin",
    "hooks",
    "plugin_hooks",
    "memories",
    "external_agent_memory_import",
    "js_repl",
    "code_mode",
    "code_mode_only",
    "code_mode_host",
    "image_generation",
    "computer_use",
    "browser_use",
    "browser_use_external",
    "in_app_browser",
    "goals",
    "request_permissions_tool",
    "default_mode_request_user_input",
    "skill_search",
    "skill_mcp_dependency_install",
    "workspace_dependencies",
];

pub fn arguments(scratch: &Path, schema: &Path, model: Option<&str>) -> Vec<String> {
    let mut args: Vec<String> = [
        "exec",
        "--ignore-user-config",
        "--strict-config",
        "--ephemeral",
        "--sandbox",
        "read-only",
        "--skip-git-repo-check",
        "--json",
        "--color",
        "never",
        "--output-schema",
    ]
    .into_iter()
    .map(str::to_owned)
    .collect();
    args.push(schema.to_string_lossy().into_owned());
    args.extend(["-C".into(), scratch.to_string_lossy().into_owned()]);
    for setting in [
        "web_search=\"disabled\"",
        "project_doc_max_bytes=0",
        "agents.enabled=false",
        "features.skip_host_skill_discovery=true",
        "tools.update_plan.enabled=false",
    ] {
        args.extend(["-c".into(), setting.into()]);
    }
    for feature in DISABLED {
        args.extend(["-c".into(), format!("features.{feature}=false")]);
    }
    if let Some(model) = model {
        args.extend(["-m".into(), model.into()]);
    }
    args.push("-".into());
    args
}

pub fn validate(response: &Response) -> Result<(), String> {
    if response.body.trim().is_empty()
        || response.body.len() > 18000
        || response.findings.len() > 12
    {
        return Err("The provider returned an empty or oversized review.".into());
    }
    let mut ids = std::collections::HashSet::new();
    for f in &response.findings {
        if !matches!(f.severity.as_str(), "minor" | "major" | "blocker")
            || f.id.trim().is_empty()
            || !ids.insert(&f.id)
            || f.detail.trim().is_empty()
            || f.correction.trim().is_empty()
            || f.detail.len() + f.correction.len() > 4000
        {
            return Err("The provider returned invalid or duplicate findings.".into());
        }
    }
    Ok(())
}

pub async fn request(
    scratch: &Path,
    prompt: &str,
    model: Option<&str>,
    seconds: u64,
    cancel: watch::Receiver<bool>,
) -> Result<Evidence, String> {
    request_using(
        scratch,
        prompt,
        model,
        seconds,
        cancel,
        crate::codex_adapter::resolve_codex_launch()?,
    )
    .await
}
async fn request_using(
    scratch: &Path,
    prompt: &str,
    model: Option<&str>,
    seconds: u64,
    mut cancel: watch::Receiver<bool>,
    launch: crate::codex_adapter::CodexLaunch,
) -> Result<Evidence, String> {
    if *cancel.borrow() {
        return Err("Cancelled.".into());
    }
    if prompt.len() > 48000 {
        return Err("Review packet exceeds the input limit.".into());
    }
    let deadline = tokio::time::Instant::now() + Duration::from_secs(seconds);
    let version_probe = tokio::time::timeout_at(
        deadline.min(tokio::time::Instant::now() + Duration::from_secs(10)),
        crate::provider_executables::command(&launch.executable)?
            .arg("--version")
            .kill_on_drop(true)
            .output(),
    );
    let version = tokio::select! {result=version_probe=>result.map_err(|_|"Provider version check timed out.")?.map_err(|e|e.to_string())?,_ = cancel.changed()=>return Err("Cancelled.".into())};
    if *cancel.borrow() {
        return Err("Cancelled.".into());
    }
    let version = String::from_utf8_lossy(&version.stdout).trim().to_owned();
    if !supported_version(&version) {
        return Err(format!(
            "Automatic onboarding requires Codex CLI 0.155.1 or newer; found {version}."
        ));
    }
    let schema_path = scratch.join("response-schema.json");
    std::fs::write(&schema_path, serde_json::to_vec(&schema()).unwrap())
        .map_err(|e| e.to_string())?;
    let mut command = crate::provider_executables::command(&launch.executable)?;
    command
        .args(arguments(scratch, &schema_path, model))
        .current_dir(scratch)
        .env("PATH", &launch.path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    if *cancel.borrow() {
        return Err("Cancelled.".into());
    }
    if tokio::time::Instant::now() >= deadline {
        return Err("Provider stage timed out before launch.".into());
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("Could not start packet reviewer: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("Provider input unavailable.")?;
    let stdout = child.stdout.take().ok_or("Provider output unavailable.")?;
    let input = prompt.to_owned();
    let run = async {
        stdin
            .write_all(input.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        stdin.shutdown().await.map_err(|e| e.to_string())?;
        drop(stdin);
        let mut reader = BufReader::new(stdout);
        let mut bytes = Vec::new();
        let mut total = 0;
        let mut thread = String::new();
        let mut body = None;
        let mut usage = None;
        loop {
            bytes.clear();
            // Bounded read before parsing; never buffer an unbounded JSONL line.
            let mut limited = (&mut reader).take(131073);
            use tokio::io::AsyncReadExt;
            let n = limited
                .read_until(b'\n', &mut bytes)
                .await
                .map_err(|e| e.to_string())?;
            if n == 0 {
                break;
            }
            total += n;
            if n > 131072 || total > 1048576 {
                return Err("Provider output limit exceeded.".into());
            }
            let event: Value =
                serde_json::from_slice(&bytes).map_err(|_| "Invalid provider event.")?;
            match event["type"].as_str().unwrap_or("") {
                "thread.started" => {
                    thread = event["thread_id"].as_str().unwrap_or("").into();
                }
                "turn.started" => {}
                "item.started" | "item.updated" | "item.completed" => {
                    let kind = event["item"]["type"].as_str().unwrap_or("");
                    match kind {
                        "agent_message"=>if event["type"]=="item.completed" {body=event["item"]["text"].as_str().map(str::to_owned);},
                        "reasoning"=>{},
                        "error" if event["item"]["message"].as_str().is_some_and(|m|m.starts_with("Under-development features enabled:")||m.starts_with("Code Mode is unavailable because code-mode host is disabled."))=>{},
                        _=>return Err(format!("Packet-only provider attempted unsupported item {kind}; stopped.")),
                    }
                }
                "turn.completed" => {
                    usage = Some(event["usage"].clone());
                }
                _ => {
                    return Err("Provider failed or returned an unsupported event; stopped.".into());
                }
            }
        }
        let status = child.wait().await.map_err(|e| e.to_string())?;
        if !status.success() {
            return Err(format!(
                "Packet provider failed (exit {status}). Check the installed CLI configuration and sign-in."
            ));
        }
        let usage = usage.ok_or("Provider did not confirm completion.")?;
        if thread.is_empty() {
            return Err("Provider did not identify the fresh thread.".into());
        }
        let response: Response =
            serde_json::from_str(&body.ok_or("Provider returned no final report.")?)
                .map_err(|_| "Invalid structured report.")?;
        validate(&response)?;
        Ok(Evidence {
            thread_id: thread,
            input_tokens: usage["input_tokens"]
                .as_u64()
                .ok_or("Missing input usage.")?,
            output_tokens: usage["output_tokens"]
                .as_u64()
                .ok_or("Missing output usage.")?,
            provider_version: version,
            response,
        })
    };
    let result = tokio::select! {
        result=tokio::time::timeout_at(deadline,run)=>result.map_err(|_|"Provider stage timed out.".to_string()).and_then(|x|x),
        _=cancel.changed()=>Err("Cancelled.".into()),
    };
    // Reap on success, timeout, malformed output and cancellation.
    if child.try_wait().map_err(|e| e.to_string())?.is_none() {
        crate::provider_executables::kill_tree(&mut child)
            .map_err(|e| format!("Could not stop provider: {e}"))?;
        tokio::time::timeout(Duration::from_secs(5), child.wait())
            .await
            .map_err(|_| "Provider cleanup timed out.")?
            .map_err(|e| e.to_string())?;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn isolated_arguments_never_use_project_cwd_or_resume() {
        let args = arguments(
            Path::new("/private/tmp/fresh"),
            Path::new("/private/tmp/schema"),
            None,
        );
        assert!(args.contains(&"--ignore-user-config".into()));
        assert!(args.contains(&"agents.enabled=false".into()));
        assert!(
            !args
                .iter()
                .any(|a| a == "resume" || a == "--dangerously-bypass-approvals-and-sandbox")
        );
    }
    #[test]
    fn version_gate_accepts_the_minimum_and_newer_and_fails_closed() {
        for accepted in ["codex-cli 0.155.1", "codex-cli 0.166.0", "codex-cli 1.0.0"] {
            assert!(supported_version(accepted), "{accepted}");
        }
        for rejected in [
            "codex-cli 0.155.0",
            "codex-cli 0.154.9",
            "codex-cli 0.166",
            "codex-cli 0.166.0.1",
            "codex-cli 0.166.0-alpha.1",
            "codex-cli +0.166.0",
            "codex 0.166.0",
            "0.166.0",
            "",
        ] {
            assert!(!supported_version(rejected), "{rejected}");
        }
    }
    #[test]
    fn malformed_findings_fail_closed() {
        assert!(
            validate(&Response {
                body: " ".into(),
                findings: vec![]
            })
            .is_err()
        );
        assert!(
            validate(&Response {
                body: "Plan".into(),
                findings: vec![Finding {
                    id: "x".into(),
                    severity: "ready".into(),
                    detail: "x".into(),
                    correction: "y".into()
                }]
            })
            .is_err()
        );
    }
}

#[cfg(all(test, unix))]
mod process_tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    async fn exercise(
        body: &str,
        seconds: u64,
        already_cancelled: bool,
    ) -> Result<Evidence, String> {
        exercise_version("codex-cli 0.155.1", body, seconds, already_cancelled).await
    }
    async fn exercise_version(
        version: &str,
        body: &str,
        seconds: u64,
        already_cancelled: bool,
    ) -> Result<Evidence, String> {
        let root =
            std::env::temp_dir().join(format!("forge-provider-fixture-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir(&root).unwrap();
        let executable = root.join("fixture");
        std::fs::write(&executable,format!("#!/bin/sh\nif [ \"$1\" = '--version' ]; then echo '{version}'; exit 0; fi\n{body}\n")).unwrap();
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o700)).unwrap();
        let (_tx, rx) = watch::channel(already_cancelled);
        let result = request_using(
            &root,
            "fixture",
            None,
            seconds,
            rx,
            crate::codex_adapter::CodexLaunch {
                executable,
                path: std::env::var_os("PATH").unwrap_or_default(),
            },
        )
        .await;
        std::fs::remove_dir_all(root).unwrap();
        result
    }
    #[tokio::test]
    async fn completed_process_requires_valid_report_and_usage() {
        let body = r#"cat >/dev/null
printf '%s\n' '{"type":"thread.started","thread_id":"fresh-1"}' '{"type":"item.completed","item":{"type":"agent_message","text":"{\"body\":\"Plan draft\",\"findings\":[]}"}}' '{"type":"turn.completed","usage":{"input_tokens":10,"output_tokens":5}}'"#;
        let result = exercise(body, 5, false).await.unwrap();
        assert_eq!(result.thread_id, "fresh-1");
        assert_eq!(result.input_tokens, 10);
    }
    #[tokio::test]
    async fn newer_cli_runs_and_older_cli_is_refused_before_launch() {
        let body = r#"cat >/dev/null
printf '%s\n' '{"type":"thread.started","thread_id":"fresh-2"}' '{"type":"item.completed","item":{"type":"agent_message","text":"{\"body\":\"Plan draft\",\"findings\":[]}"}}' '{"type":"turn.completed","usage":{"input_tokens":10,"output_tokens":5}}'"#;
        let result = exercise_version("codex-cli 0.166.0", body, 5, false)
            .await
            .unwrap();
        assert_eq!(result.provider_version, "codex-cli 0.166.0");
        let refused = exercise_version("codex-cli 0.154.0", body, 5, false)
            .await
            .unwrap_err();
        assert!(refused.contains("0.155.1 or newer"), "{refused}");
    }
    #[tokio::test]
    async fn tool_attempt_missing_completion_and_malformed_json_fail() {
        for body in [
            "echo 'not JSON'",
            "echo '{\"type\":\"item.started\",\"item\":{\"type\":\"command_execution\"}}'",
            "echo '{\"type\":\"thread.started\",\"thread_id\":\"x\"}'",
        ] {
            assert!(exercise(body, 5, false).await.is_err());
        }
    }
    #[tokio::test]
    async fn deadline_and_pre_cancel_reap_without_success() {
        assert!(
            exercise("sleep 5", 1, false)
                .await
                .unwrap_err()
                .contains("timed out")
        );
        assert_eq!(exercise("exit 0", 5, true).await.unwrap_err(), "Cancelled.");
    }
}
