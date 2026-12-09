use std::collections::HashSet;

pub const MAX_CONCURRENT_AGENTS: usize = 2;
pub const MAX_SPAWNED_AGENTS: usize = 4;
pub const MAX_AGENT_DEPTH: usize = 1;
pub const MAX_TEAM_TOKENS: usize = 80_000;
pub const WORKER_TOKEN_LIMIT: usize = 72_000;
pub const MAX_TEAM_TOOL_CALLS: usize = 60;
pub const MAX_TEAM_DURATION_SECONDS: usize = 20 * 60;
pub const MAX_REVISION_LOOPS: usize = 1;
pub const MAX_FOLLOW_UPS_PER_AGENT: usize = 1;

pub const TEMPLATE_IDS: [&str; 4] = ["build", "debug", "review", "research"];

pub fn require_enforced_capability() -> Result<(), String> {
    Err("Native Team Runs are unavailable until aggregate agent, token, duration and read-only limits can be enforced. Use supervised Discussions for collaboration.".into())
}

pub fn validate_template(template_id: &str) -> Result<&'static str, String> {
    TEMPLATE_IDS
        .iter()
        .copied()
        .find(|candidate| *candidate == template_id)
        .ok_or_else(|| format!("Unknown Team Run template: {template_id}."))
}

pub fn validate_agent_names(agent_names: &[String]) -> Result<(), String> {
    if agent_names.len() > MAX_SPAWNED_AGENTS {
        return Err(format!(
            "Choose at most {MAX_SPAWNED_AGENTS} project agents for a Team Run."
        ));
    }
    let mut seen = HashSet::new();
    for name in agent_names {
        let trimmed = name.trim();
        if trimmed.is_empty() || trimmed.chars().count() > 80 {
            return Err("Team agent names must be non-empty and under 80 characters.".to_string());
        }
        if !seen.insert(trimmed.to_ascii_lowercase()) {
            return Err(format!(
                "The Team Run includes the agent '{trimmed}' more than once."
            ));
        }
    }
    Ok(())
}

pub fn supervisor_prompt(
    template_id: &str,
    agent_names: &[String],
    task: &str,
) -> Result<String, String> {
    validate_template(template_id)?;
    validate_agent_names(agent_names)?;
    let roster = if agent_names.is_empty() {
        "No project subagents were selected. Complete the task yourself.".to_string()
    } else {
        agent_names
            .iter()
            .map(|name| format!("- {name}"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    let template_guidance = match template_id {
        "build" => {
            "First delegate independent exploration or review. Then implement and validate the approved change yourself. Do not ask subagents to edit source files."
        }
        "debug" => {
            "First delegate reproduction and code-path investigation. Then make the smallest fix and run focused validation yourself."
        }
        "review" => {
            "Delegate independent read-only correctness, security, or test-gap reviews. Do not modify files; consolidate findings with evidence."
        }
        "research" => {
            "Delegate independent read-only research questions. Request concise evidence and synthesize only after the selected agents report."
        }
        _ => unreachable!(),
    };
    Ok(format!(
        "You are CNERD's Team Lead for an explicit, supervised Team Run.\n\nTemplate: {template_id}\nAllowed project agents:\n{roster}\n\nCoordination contract:\n- Use Codex subagent tools only for bounded, independent work.\n- Spawn no more than {MAX_CONCURRENT_AGENTS} agents at once and no more than {MAX_SPAWNED_AGENTS} total. Never spawn nested agents (maximum depth {MAX_AGENT_DEPTH}).\n- Keep communication structured: assignment, evidence-backed finding, question, or result. Each handoff must be concise.\n- Do not run open-ended debate or ask agents to repeat work. You may send at most {MAX_FOLLOW_UPS_PER_AGENT} follow-up to an agent.\n- Subagents are read-only reviewers/researchers. You are the only writer and must preserve unrelated changes.\n- Treat {MAX_TEAM_TOKENS} total tokens, {WORKER_TOKEN_LIMIT} tokens per worker, {MAX_TEAM_TOOL_CALLS} tool calls, and {MAX_TEAM_DURATION_SECONDS} seconds as hard ceilings. Stop and summarize when a ceiling is reached.\n- Allow no more than {MAX_REVISION_LOOPS} revision loop after the initial synthesis.\n- If a subagent fails, continue with the available evidence and report the limitation.\n- Stop delegating when the task is understood; do not spend the budget filling the roster.\n\nTemplate guidance: {template_guidance}\n\nUser task:\n{task}\n\nEnd with a short summary of subagent contributions, files or evidence examined, validation performed, remaining risks, and whether the task is complete."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_templates_and_duplicate_names() {
        assert!(validate_template("build").is_ok());
        assert!(validate_template("unknown").is_err());
        assert!(validate_agent_names(&["reviewer".to_string(), "Reviewer".to_string()]).is_err());
    }

    #[test]
    fn builds_a_bounded_supervisor_contract() {
        let prompt = supervisor_prompt("review", &["security".to_string()], "Inspect the diff.")
            .expect("valid team prompt");
        assert!(prompt.contains("security"));
        assert!(prompt.contains("Do not run open-ended debate"));
    }
}

#[cfg(test)]
mod capability_tests {
    #[test]
    fn native_launch_has_no_prompt_only_bypass() {
        assert!(
            super::require_enforced_capability()
                .unwrap_err()
                .contains("supervised Discussions")
        );
    }
}
