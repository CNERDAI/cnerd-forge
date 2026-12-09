use crate::core::{DeliveryWorkflow, WorkflowStep};

pub const ACTIVE: &str = "active";
pub const COMPLETED: &str = "completed";
pub const ENDED: &str = "ended";

pub const BLOCKED: &str = "blocked";
pub const READY: &str = "ready";
pub const RUNNING: &str = "running";
pub const AWAITING_CHECKPOINT: &str = "awaiting_checkpoint";
pub const STEP_COMPLETED: &str = "completed";
pub const FAILED: &str = "failed";
pub const STEP_ENDED: &str = "ended";

pub const MAX_OBJECTIVE_CHARACTERS: usize = 2_000;
pub const MAX_HANDOFF_CHARACTERS: usize = 2_000;

pub struct StageDefinition {
    pub role: &'static str,
    pub name: &'static str,
    pub instructions: &'static str,
}

pub fn delivery_stages() -> [StageDefinition; 6] {
    [
        StageDefinition {
            role: "architect",
            name: "Specification",
            instructions: "Map the relevant system, constraints, interfaces, and smallest coherent implementation plan. Do not implement. End with concrete decisions a Builder can act on.",
        },
        StageDefinition {
            role: "architect",
            name: "Plan",
            instructions: "Produce an ordered, bounded implementation plan from the approved specification. Identify acceptance checks, dependencies, risks and delivery boundary. Do not implement.",
        },
        StageDefinition {
            role: "builder",
            name: "Builder",
            instructions: "Implement the approved scope, preserve unrelated work, and run the narrowest relevant validation. End with what changed, validation evidence, and known risks for review.",
        },
        StageDefinition {
            role: "tester",
            name: "Verify",
            instructions: "Exercise the approved result and acceptance criteria; record reproducible checks, artifact identities and failures. Do not change product implementation. A completed response is not passing verification.",
        },
        StageDefinition {
            role: "reviewer",
            name: "Review",
            instructions: "Independently inspect the specification, implementation and verification evidence. Report concrete blocking findings or a supported no-findings result. Do not edit product files or approve your own implementation.",
        },
        StageDefinition {
            role: "builder",
            name: "Delivery",
            instructions: "Deliver only to the explicitly authorized boundary. Hand over reviewed artifacts unless deployment or installation is authorized. For consequential delivery preserve recovery and verify actual postconditions. Human final acceptance remains separate.",
        },
    ]
}

pub fn validate_objective(objective: &str) -> Result<String, String> {
    let objective = objective.trim();
    if objective.chars().count() < 3 {
        return Err("Describe a concrete workflow objective.".to_string());
    }
    if objective.chars().count() > MAX_OBJECTIVE_CHARACTERS {
        return Err(format!(
            "Keep the workflow objective under {MAX_OBJECTIVE_CHARACTERS} characters."
        ));
    }
    Ok(objective.to_string())
}

pub fn validate_retry_limit(retry_limit: i64) -> Result<(), String> {
    if !(0..=3).contains(&retry_limit) {
        return Err("Choose between zero and three retries per stage.".to_string());
    }
    Ok(())
}

pub fn validate_handoff(handoff: &str) -> Result<String, String> {
    let handoff = handoff.trim();
    if handoff.chars().count() < 3 {
        return Err("Add a concise checkpoint note before continuing.".to_string());
    }
    if handoff.chars().count() > MAX_HANDOFF_CHARACTERS {
        return Err(format!(
            "Keep the checkpoint note under {MAX_HANDOFF_CHARACTERS} characters."
        ));
    }
    Ok(handoff.to_string())
}

pub fn automatic_handoff(stage_name: &str, result: &str) -> Result<String, String> {
    let result = result.trim();
    if result.is_empty() {
        return Err(format!(
            "The {stage_name} session finished without a text result to pass forward. Review it and approve the checkpoint manually."
        ));
    }
    let prefix = format!("Auto-approved {stage_name} handoff:\n");
    let available = MAX_HANDOFF_CHARACTERS.saturating_sub(prefix.chars().count());
    let result = if result.chars().count() <= available {
        result.to_string()
    } else {
        let tail_length = available.saturating_sub(1);
        let mut tail = result.chars().rev().take(tail_length).collect::<Vec<_>>();
        tail.reverse();
        format!("…{}", tail.into_iter().collect::<String>())
    };
    validate_handoff(&format!("{prefix}{result}"))
}

pub fn step_prompt(
    workflow: &DeliveryWorkflow,
    step: &WorkflowStep,
    approved_handoff: Option<&str>,
) -> String {
    let mut prompt = format!(
        "CNERD delivery workflow: stage {} of {} — {}\n\nWorkflow objective:\n{}\n\nStage contract:\n{}",
        step.position + 1,
        workflow.steps.len(),
        step.name,
        workflow.objective,
        step.instructions
    );
    if let Some(handoff) = approved_handoff {
        prompt.push_str("\n\nHuman-approved handoff from the previous stage:\n");
        prompt.push_str(handoff);
    }
    prompt.push_str("\n\nDurable quality references (use cnerd quality show <run-id>):");
    for previous in workflow
        .steps
        .iter()
        .filter(|previous| previous.position < step.position)
    {
        if let Some(run_id) = &previous.run_id {
            prompt.push_str(&format!("\n{}: run {}", previous.name, run_id));
        }
    }
    prompt.push_str(
        "\n\nWork only on this stage. Do not start a later workflow stage. The user will review the result at a checkpoint before anything continues.",
    );
    prompt
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workflow_inputs_are_bounded() {
        assert!(validate_objective("Ship the profile workflow").is_ok());
        assert!(validate_objective("x").is_err());
        assert!(validate_retry_limit(3).is_ok());
        assert!(validate_retry_limit(4).is_err());
        assert!(validate_handoff("Plan approved; keep SQLite local.").is_ok());
        assert!(validate_handoff(&"x".repeat(2_001)).is_err());
        let automatic = automatic_handoff("Builder", &"x".repeat(2_100))
            .expect("build bounded automatic handoff");
        assert!(automatic.starts_with("Auto-approved Builder handoff:\n…"));
        assert_eq!(automatic.chars().count(), MAX_HANDOFF_CHARACTERS);
        assert!(automatic_handoff("Builder", "  ").is_err());
    }
}
