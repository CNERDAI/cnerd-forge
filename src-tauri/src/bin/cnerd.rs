#[cfg(not(feature = "native-qa"))]
use std::process::Command;
use std::{
    env, fs,
    io::{self, IsTerminal, Read, Write},
    process::ExitCode,
};

use cnerd_agent_center_lib::{
    application_contract::{LocalCommandId, LocalResponse, MAX_LOCAL_REQUEST_BYTES},
    local_control,
};
use serde_json::{Value, json};

const EXIT_USAGE: u8 = 2;
const EXIT_APP_UNAVAILABLE: u8 = 3;
const EXIT_AUTH: u8 = 4;
const EXIT_PERMISSION: u8 = 5;
const EXIT_STATE: u8 = 6;
const EXIT_RUNTIME: u8 = 7;
const EXIT_INTERNAL: u8 = 8;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err((code, message)) => {
            eprintln!("cnerd: {message}");
            ExitCode::from(code)
        }
    }
}

fn run() -> Result<(), (u8, String)> {
    cnerd_agent_center_lib::native_paths::validate_activation().map_err(internal)?;
    let mut args = env::args().skip(1).collect::<Vec<_>>();
    let json_output = remove_flag(&mut args, "--json");
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--yes" | "-y" | "--non-interactive"))
    {
        return Err(usage(
            "CNERD does not support unattended mutation flags; confirmations require a person at a terminal.",
        ));
    }
    if args.is_empty() || matches!(args[0].as_str(), "help" | "--help" | "-h") {
        print_help();
        return Ok(());
    }
    if args[0] == "version" || matches!(args[0].as_str(), "--version" | "-V") {
        println!("cnerd {} (local contract v1)", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    if args[0] == "app" && args.get(1).map(String::as_str) == Some("open") {
        #[cfg(feature = "native-qa")]
        return Err(usage(
            "Launch the isolated QA app with qa:native; app open is disabled.",
        ));
        #[cfg(not(feature = "native-qa"))]
        {
            require_tty()?;
            return open_app();
        }
    }

    let (command, payload, mutation, confirmation) = parse_command(&args)?;
    if mutation {
        require_tty()?;
    }
    if let Some(message) = confirmation {
        let target = confirmation_target(command, &payload)?;
        eprintln!(
            "Resolved target:\n{}",
            serde_json::to_string_pretty(&target).map_err(internal)?
        );
        confirm(&message)?;
    }
    let response = local_control::send(command, payload).map_err(classify_transport_error)?;
    render(response, json_output)
}

fn parse_command(
    args: &[String],
) -> Result<(LocalCommandId, Value, bool, Option<String>), (u8, String)> {
    let top = args[0].as_str();
    let sub = args.get(1).map(String::as_str).unwrap_or("");
    let value = |name: &str| flag_value(args, name);
    let positional = |index: usize, label: &str| {
        args.get(index)
            .cloned()
            .ok_or_else(|| usage(format!("Missing {label}.")))
    };
    match (top, sub) {
        ("status", _) => Ok((LocalCommandId::Status, json!({}), false, None)),
        ("app", "focus") => Ok((LocalCommandId::AppFocus, json!({}), true, None)),
        ("project", "list") => Ok((LocalCommandId::ProjectList, json!({}), false, None)),
        ("project", "show") => Ok((
            LocalCommandId::ProjectShow,
            json!({ "project": positional(2, "project ID or unique name")? }),
            false,
            None,
        )),
        ("project", "select") => Ok((
            LocalCommandId::ProjectSelect,
            json!({ "project": positional(2, "project ID or unique name")? }),
            true,
            None,
        )),
        ("provider", "list") => Ok((LocalCommandId::ProviderList, json!({}), false, None)),
        ("provider", "show") => Ok((
            LocalCommandId::ProviderShow,
            json!({ "provider": positional(2, "provider ID or unique name")? }),
            false,
            None,
        )),
        ("agent", "list") => Ok((
            LocalCommandId::AgentList,
            json!({ "project": required(value("--project"), "--project")? }),
            false,
            None,
        )),
        ("environment", "list") => Ok((
            LocalCommandId::EnvironmentList,
            json!({ "project": required(value("--project"), "--project")? }),
            false,
            None,
        )),
        ("environment", "show") => Ok((
            LocalCommandId::EnvironmentShow,
            json!({
                "environment": positional(2, "environment ID or unique name")?,
                "project": value("--project"),
            }),
            false,
            None,
        )),
        ("environment", "create") => Ok((
            LocalCommandId::EnvironmentCreate,
            json!({
                "project": required(value("--project"), "--project")?,
                "name": required(value("--name"), "--name")?,
            }),
            true,
            Some("Create this managed Git worktree from the clean current HEAD?".to_string()),
        )),
        ("environment", "archive") => {
            let environment = positional(2, "environment ID")?;
            Ok((
                LocalCommandId::EnvironmentArchive,
                json!({ "environment": environment, "project": value("--project") }),
                true,
                Some("Archive this managed environment and block new launches?".to_string()),
            ))
        }
        ("environment", "remove") => {
            let environment = positional(2, "environment ID")?;
            Ok((
                LocalCommandId::EnvironmentRemove,
                json!({ "environment": environment, "project": value("--project") }),
                true,
                Some(
                    "Remove this clean managed worktree? Its Git branch will be retained."
                        .to_string(),
                ),
            ))
        }
        ("environment", "reconcile") => Ok((
            LocalCommandId::EnvironmentReconcile,
            json!({ "project": required(value("--project"), "--project")? }),
            true,
            None,
        )),
        ("permission", "show") => Ok((LocalCommandId::PermissionShow, json!({}), false, None)),
        ("permission", "set-ceiling") => {
            let ceiling = positional(2, "read-only or workspace-write")?;
            Ok((
                LocalCommandId::PermissionSetCeiling,
                json!({ "ceiling": ceiling }),
                true,
                Some(format!(
                    "Set the machine agent-permission ceiling to {ceiling}?"
                )),
            ))
        }
        ("session", "list") => Ok((
            LocalCommandId::SessionList,
            json!({ "project": required(value("--project"), "--project")? }),
            false,
            None,
        )),
        ("session", "start") => Ok((
            LocalCommandId::SessionStart,
            json!({
                "project": required(value("--project"), "--project")?,
                "agent": required(value("--agent"), "--agent")?,
                "environment": value("--environment"),
                "approvalMode": if args.iter().any(|arg| arg == "--auto-safe") { "auto_safe" } else { "manual" },
            }),
            true,
            None,
        )),
        ("session", "resume") => Ok((
            LocalCommandId::SessionResume,
            json!({ "session": positional(2, "session ID")? }),
            true,
            None,
        )),
        ("session", "send") => {
            let prompt = if let Some(prompt) = value("--prompt") {
                prompt
            } else if let Some(path) = value("--prompt-file") {
                read_prompt_file(&path)?
            } else {
                return Err(usage("Use --prompt or --prompt-file."));
            };
            Ok((
                LocalCommandId::SessionSend,
                json!({
                    "session": positional(2, "session ID")?,
                    "prompt": prompt,
                    "attachmentPaths": repeated_flag_values(args, "--attachment"),
                }),
                true,
                None,
            ))
        }
        ("session", "close") => {
            let session = positional(2, "session ID")?;
            Ok((
                LocalCommandId::SessionClose,
                json!({ "session": session }),
                true,
                Some("Close this live session?".to_string()),
            ))
        }
        ("quality", "begin") => Ok((
            LocalCommandId::QualityBegin,
            json!({"task":positional(2,"current task ID")?,"objective":required(value("--objective"),"--objective")?}),
            false,
            None,
        )),
        ("quality", "show") => Ok((
            LocalCommandId::QualityShow,
            json!({"run": positional(2,"run ID")?}),
            false,
            None,
        )),
        ("quality", "candidate") => Ok((
            LocalCommandId::QualityCandidate,
            json!({"task": positional(2,"task ID")?,"revision": required(value("--revision"),"--revision")?.parse::<i64>().map_err(|_|usage("Revision must be an integer"))?,"requirement":required(value("--requirement"),"--requirement")?,"observation":required(value("--observation"),"--observation")?}),
            false,
            None,
        )),
        ("run", "show") => Ok((
            LocalCommandId::RunShow,
            json!({ "run": positional(2, "run ID")? }),
            false,
            None,
        )),
        ("run", "wait") => Ok((
            LocalCommandId::RunWait,
            json!({
                "run": positional(2, "run ID")?,
                "timeoutSeconds": value("--timeout")
                    .map(|value| value.parse::<u64>().map_err(|_| usage("--timeout must be an integer from 1 to 60.")))
                    .transpose()?
                    .map(|timeout| {
                        if (1..=60).contains(&timeout) {
                            Ok(timeout)
                        } else {
                            Err(usage("--timeout must be an integer from 1 to 60."))
                        }
                    })
                    .transpose()?
                    .unwrap_or(60),
            }),
            false,
            None,
        )),
        ("run", "cancel") => {
            let run = positional(2, "run ID")?;
            Ok((
                LocalCommandId::RunCancel,
                json!({ "run": run }),
                true,
                Some("Cancel this active run?".to_string()),
            ))
        }
        ("approval", "list") => Ok((
            LocalCommandId::ApprovalList,
            json!({ "run": required(value("--run"), "--run")? }),
            false,
            None,
        )),
        ("approval", "show") => Ok((
            LocalCommandId::ApprovalShow,
            json!({
                "run": required(value("--run"), "--run")?,
                "approval": positional(2, "approval ID")?,
            }),
            false,
            None,
        )),
        ("approval", "allow" | "deny") => {
            let allow = sub == "allow";
            Ok((
                if allow {
                    LocalCommandId::ApprovalAllow
                } else {
                    LocalCommandId::ApprovalDeny
                },
                json!({
                    "run": required(value("--run"), "--run")?,
                    "approval": positional(2, "approval ID")?,
                }),
                true,
                Some(
                    if allow {
                        "Allow this provider action after reviewing its exact details?"
                    } else {
                        "Deny this provider action?"
                    }
                    .to_string(),
                ),
            ))
        }
        _ => Err(usage("Unknown command. Run `cnerd help` for usage.")),
    }
}

fn read_prompt_file(path: &str) -> Result<String, (u8, String)> {
    let maximum = MAX_LOCAL_REQUEST_BYTES / 2;
    let file = fs::File::open(path)
        .map_err(|error| (EXIT_USAGE, format!("Could not read {path}: {error}")))?;
    let mut prompt = String::new();
    file.take((maximum + 1) as u64)
        .read_to_string(&mut prompt)
        .map_err(|error| {
            (
                EXIT_USAGE,
                format!("Could not read {path} as UTF-8 text: {error}"),
            )
        })?;
    if prompt.len() > maximum {
        return Err(usage(format!(
            "The prompt file exceeds the {maximum}-byte local request limit."
        )));
    }
    Ok(prompt)
}

fn confirmation_target(command: LocalCommandId, payload: &Value) -> Result<Value, (u8, String)> {
    let preview = match command {
        LocalCommandId::EnvironmentCreate => Some((
            LocalCommandId::ProjectShow,
            json!({ "project": payload.get("project").cloned().unwrap_or(Value::Null) }),
        )),
        LocalCommandId::EnvironmentArchive | LocalCommandId::EnvironmentRemove => {
            Some((LocalCommandId::EnvironmentShow, payload.clone()))
        }
        LocalCommandId::RunCancel => Some((
            LocalCommandId::RunShow,
            json!({ "run": payload.get("run").cloned().unwrap_or(Value::Null) }),
        )),
        LocalCommandId::ApprovalAllow | LocalCommandId::ApprovalDeny => {
            Some((LocalCommandId::ApprovalShow, payload.clone()))
        }
        _ => None,
    };
    let Some((preview_command, preview_payload)) = preview else {
        return Ok(payload.clone());
    };
    let response =
        local_control::send(preview_command, preview_payload).map_err(classify_transport_error)?;
    if response.ok {
        Ok(response.result.unwrap_or(Value::Null))
    } else {
        let error = response
            .error
            .map(|error| error.message)
            .unwrap_or_else(|| "The confirmation target could not be resolved.".to_string());
        Err((EXIT_STATE, error))
    }
}

fn render(response: LocalResponse, json_output: bool) -> Result<(), (u8, String)> {
    if !response.ok {
        let error = response.error.unwrap_or_else(|| {
            cnerd_agent_center_lib::application_contract::LocalError {
                code: "internal".to_string(),
                message: "The local command failed without an error payload.".to_string(),
                details: None,
                retryable: false,
            }
        });
        let exit = match error.code.as_str() {
            "app_unavailable" => EXIT_APP_UNAVAILABLE,
            "authentication_failed" | "protocol_mismatch" => EXIT_AUTH,
            "permission_denied" => EXIT_PERMISSION,
            "state_conflict" => EXIT_STATE,
            "provider_error" | "server_busy" => EXIT_RUNTIME,
            "invalid_payload" | "invalid_request" | "request_too_large" => EXIT_USAGE,
            _ => EXIT_INTERNAL,
        };
        return Err((exit, error.message));
    }
    let result = response.result.unwrap_or(Value::Null);
    if json_output {
        println!("{}", serde_json::to_string(&result).map_err(internal)?);
    } else if let Some(value) = result.as_str() {
        println!("{value}");
    } else {
        println!(
            "{}",
            serde_json::to_string_pretty(&result).map_err(internal)?
        );
    }
    Ok(())
}

fn require_tty() -> Result<(), (u8, String)> {
    require_controlling_terminal(io::stdin().is_terminal(), io::stderr().is_terminal())
}

fn require_controlling_terminal(
    stdin_is_terminal: bool,
    stderr_is_terminal: bool,
) -> Result<(), (u8, String)> {
    if !stdin_is_terminal || !stderr_is_terminal {
        return Err((
            EXIT_PERMISSION,
            "This state-changing command requires an interactive terminal. There is no unattended bypass."
                .to_string(),
        ));
    }
    Ok(())
}

fn confirm(message: &str) -> Result<(), (u8, String)> {
    eprint!("{message} [y/N] ");
    io::stderr().flush().map_err(internal)?;
    let mut answer = String::new();
    io::stdin().read_line(&mut answer).map_err(internal)?;
    if !matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes") {
        return Err((EXIT_PERMISSION, "Cancelled by user.".to_string()));
    }
    Ok(())
}

#[cfg(not(feature = "native-qa"))]
fn open_app() -> Result<(), (u8, String)> {
    #[cfg(target_os = "macos")]
    let status = Command::new("/usr/bin/open")
        .args(["-b", "com.cnerd.agentcenter"])
        .status();
    #[cfg(target_os = "windows")]
    let status = Command::new("cmd")
        .args(["/C", "start", "", "CNerd Forge"])
        .status();
    #[cfg(all(unix, not(target_os = "macos")))]
    let status = Command::new("gtk-launch").arg("CNerd Forge").status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err((
            EXIT_APP_UNAVAILABLE,
            format!("The app launcher exited with {status}."),
        )),
        Err(error) => Err((
            EXIT_APP_UNAVAILABLE,
            format!("The app could not be opened: {error}"),
        )),
    }
}

fn flag_value(args: &[String], flag: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == flag)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn repeated_flag_values(args: &[String], flag: &str) -> Vec<String> {
    args.iter()
        .enumerate()
        .filter_map(|(index, arg)| (arg == flag).then(|| args.get(index + 1)).flatten())
        .cloned()
        .collect()
}

fn remove_flag(args: &mut Vec<String>, flag: &str) -> bool {
    if let Some(index) = args.iter().position(|arg| arg == flag) {
        args.remove(index);
        true
    } else {
        false
    }
}

fn required(value: Option<String>, flag: &str) -> Result<String, (u8, String)> {
    value.ok_or_else(|| usage(format!("Missing {flag}.")))
}

fn usage(message: impl Into<String>) -> (u8, String) {
    (EXIT_USAGE, message.into())
}

fn internal(error: impl std::fmt::Display) -> (u8, String) {
    (EXIT_INTERNAL, error.to_string())
}

fn classify_transport_error(message: String) -> (u8, String) {
    let lowered = message.to_ascii_lowercase();
    let authentication_or_protocol = [
        "authenticate",
        "authentication",
        "contract versions",
        "credential store",
        "local-control token",
        "protected current-user",
        "unexpected endpoint",
        "descriptor is invalid",
        "socket is not protected",
    ]
    .iter()
    .any(|marker| lowered.contains(marker));
    (
        if authentication_or_protocol {
            EXIT_AUTH
        } else {
            EXIT_APP_UNAVAILABLE
        },
        message,
    )
}

fn print_help() {
    println!(
        "CNerd Forge command line\n\n\
Usage: cnerd <area> <command> [options]\n\n\
Areas:\n  quality begin <task-id> --objective <text> | show <run-id> | candidate <task-id> --revision <n> --requirement <id> --observation <text>\n  status\n  app open|focus\n  project list|show|select\n  provider list|show\n  agent list --project <id>\n  environment list|show|create|archive|remove|reconcile\n  permission show|set-ceiling\n  session list|start|resume|send|close\n  run show|wait|cancel\n  approval list|show|allow|deny\n\n\
Read commands accept --json. State-changing commands require a real interactive terminal."
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_maps_read_only_status() {
        let args = vec!["status".to_string()];
        let parsed = parse_command(&args).unwrap();
        assert_eq!(parsed.0, LocalCommandId::Status);
        assert!(!parsed.2);
    }

    #[test]
    fn approval_allow_requires_confirmation() {
        let args = vec![
            "approval".to_string(),
            "allow".to_string(),
            "approval-1".to_string(),
            "--run".to_string(),
            "run-1".to_string(),
        ];
        let parsed = parse_command(&args).unwrap();
        assert_eq!(parsed.0, LocalCommandId::ApprovalAllow);
        assert!(parsed.2);
        assert!(parsed.3.is_some());
    }

    #[test]
    fn every_mutation_requires_a_tty_and_high_impact_targets_confirm() {
        let commands = [
            (vec!["app", "focus"], false),
            (vec!["project", "select", "project-1"], false),
            (
                vec![
                    "environment",
                    "create",
                    "--project",
                    "project-1",
                    "--name",
                    "Feature",
                ],
                true,
            ),
            (vec!["environment", "archive", "environment-1"], true),
            (vec!["environment", "remove", "environment-1"], true),
            (
                vec!["environment", "reconcile", "--project", "project-1"],
                false,
            ),
            (vec!["permission", "set-ceiling", "read-only"], true),
            (
                vec![
                    "session",
                    "start",
                    "--project",
                    "project-1",
                    "--agent",
                    "agent-1",
                ],
                false,
            ),
            (vec!["session", "resume", "session-1"], false),
            (
                vec!["session", "send", "session-1", "--prompt", "Inspect"],
                false,
            ),
            (vec!["session", "close", "session-1"], true),
            (vec!["run", "cancel", "run-1"], true),
            (
                vec!["approval", "deny", "approval-1", "--run", "run-1"],
                true,
            ),
        ];
        for (args, requires_confirmation) in commands {
            let args = args.into_iter().map(str::to_string).collect::<Vec<_>>();
            let parsed = parse_command(&args).expect("parse mutation");
            assert!(
                parsed.2,
                "{} must require a controlling TTY",
                args.join(" ")
            );
            assert_eq!(
                parsed.3.is_some(),
                requires_confirmation,
                "{} confirmation policy",
                args.join(" ")
            );
        }
    }

    #[test]
    fn tty_policy_has_no_noninteractive_bypass() {
        assert!(require_controlling_terminal(true, true).is_ok());
        assert_eq!(
            require_controlling_terminal(false, true)
                .expect_err("stdin must be a terminal")
                .0,
            EXIT_PERMISSION
        );
        assert_eq!(
            require_controlling_terminal(true, false)
                .expect_err("stderr must be a terminal")
                .0,
            EXIT_PERMISSION
        );
    }

    #[test]
    fn structured_error_codes_map_to_stable_exit_codes() {
        for (error_code, exit_code) in [
            ("app_unavailable", EXIT_APP_UNAVAILABLE),
            ("authentication_failed", EXIT_AUTH),
            ("protocol_mismatch", EXIT_AUTH),
            ("permission_denied", EXIT_PERMISSION),
            ("state_conflict", EXIT_STATE),
            ("provider_error", EXIT_RUNTIME),
            ("internal_failure", EXIT_INTERNAL),
            ("invalid_payload", EXIT_USAGE),
        ] {
            let error = render(
                LocalResponse::failure("request", error_code, "fixture", false),
                true,
            )
            .expect_err("render structured failure");
            assert_eq!(error.0, exit_code, "{error_code} exit code");
        }
    }

    #[test]
    fn transport_authentication_and_protocol_failures_have_the_auth_exit_code() {
        for message in [
            "The installed CLI and desktop app use different contract versions.",
            "The local-control token in the credential store is invalid.",
            "The CNERD local-control descriptor contains an unexpected endpoint.",
        ] {
            assert_eq!(classify_transport_error(message.to_string()).0, EXIT_AUTH);
        }
        assert_eq!(
            classify_transport_error("CNerd Forge is not running.".to_string()).0,
            EXIT_APP_UNAVAILABLE
        );
    }

    #[test]
    fn wait_timeout_rejects_invalid_input_instead_of_silently_defaulting() {
        let args = vec![
            "run".to_string(),
            "wait".to_string(),
            "run-1".to_string(),
            "--timeout".to_string(),
            "later".to_string(),
        ];
        assert_eq!(
            parse_command(&args).expect_err("invalid timeout").0,
            EXIT_USAGE
        );

        let too_long = vec![
            "run".to_string(),
            "wait".to_string(),
            "run-1".to_string(),
            "--timeout".to_string(),
            "61".to_string(),
        ];
        assert_eq!(
            parse_command(&too_long).expect_err("long timeout").0,
            EXIT_USAGE
        );
    }

    #[test]
    fn prompt_file_is_read_into_the_bounded_session_request() {
        let path = std::env::temp_dir().join(format!("cnerd-prompt-{}.txt", uuid::Uuid::new_v4()));
        fs::write(&path, "Review the selected environment.").expect("write prompt fixture");
        let args = vec![
            "session".to_string(),
            "send".to_string(),
            "session-1".to_string(),
            "--prompt-file".to_string(),
            path.to_string_lossy().to_string(),
        ];
        let parsed = parse_command(&args).expect("parse prompt file");
        assert_eq!(parsed.0, LocalCommandId::SessionSend);
        assert_eq!(parsed.1["prompt"], "Review the selected environment.");
        fs::remove_file(path).expect("remove prompt fixture");
    }

    #[test]
    fn prompt_files_over_the_local_request_budget_are_rejected() {
        let path = std::env::temp_dir().join(format!("cnerd-prompt-{}.txt", uuid::Uuid::new_v4()));
        fs::write(&path, vec![b'x'; MAX_LOCAL_REQUEST_BYTES / 2 + 1])
            .expect("write oversized prompt fixture");
        assert_eq!(
            read_prompt_file(path.to_str().expect("prompt path"))
                .expect_err("reject oversized prompt")
                .0,
            EXIT_USAGE
        );
        fs::remove_file(path).expect("remove oversized prompt fixture");
    }
}
