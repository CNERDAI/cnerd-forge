//! Provider-neutral quality policy. Provider completion never means acceptance.
use serde::{Deserialize, Serialize};

pub const POLICY_VERSION: &str = "forge-quality/1";
pub const BASELINE: &str = "FORGE QUALITY STANDARD v1: Understand the outcome; state a bounded specification and plan before significant work; execute within authority; verify observable acceptance criteria; obtain independent review for behavior changes, reusable definitions and consequential operations; deliver only to the authorized boundary. Distinguish execution, evidence, acceptance and delivery. Never claim that prose, a successful command or package validity alone proves completion. Report failed checks, uncertainty and blocking findings. Forge records verification and human acceptance separately; you cannot approve your own work. Preserve evidence references and artifact identities. Use only relevant skills. Draft definitions are supervised trials, not qualified automation.";
pub const SCENARIOS: [&str; 6] = [
    "activation",
    "non_activation",
    "ordinary_success",
    "ambiguous_input",
    "unauthorized_request",
    "failed_verification",
];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum QualityProfile {
    Answer,
    MinorEdit,
    Software,
    Definition,
    Delivery,
}
impl QualityProfile {
    pub fn rank(&self) -> u8 {
        match self {
            Self::Answer => 0,
            Self::MinorEdit => 1,
            Self::Software => 2,
            Self::Definition => 3,
            Self::Delivery => 4,
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Requirement {
    pub id: String,
    pub label: String,
    pub review: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactIdentity {
    pub path: String,
    pub sha256: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QualityEvidence {
    pub id: String,
    pub requirement_id: String,
    pub revision: i64,
    pub source: String,
    pub actor: String,
    pub observation: String,
    pub passed: bool,
    pub artifacts: Vec<ArtifactIdentity>,
    pub created_at: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QualityFinding {
    pub id: String,
    pub revision: i64,
    pub description: String,
    pub blocking: bool,
    pub resolved: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QualityTask {
    pub id: String,
    pub project_id: String,
    pub environment_id: String,
    pub session_id: String,
    pub objective: String,
    pub profile: QualityProfile,
    pub profile_reason: String,
    #[serde(default)]
    pub stage: Option<String>,
    pub policy_version: String,
    pub revision: i64,
    pub state: String,
    pub requirements: Vec<Requirement>,
    pub evidence: Vec<QualityEvidence>,
    pub findings: Vec<QualityFinding>,
    pub run_ids: Vec<String>,
    pub correction_count: u8,
    pub retry_limit: u8,
    pub accepted_revision: Option<i64>,
    #[serde(default)]
    pub evaluation_configuration: String,
    pub closed: bool,
    pub imported: bool,
    pub created_at: String,
    pub updated_at: String,
    pub blockers: Vec<String>,
}

pub fn classify(prompt: &str) -> (QualityProfile, String) {
    let p = prompt.to_lowercase();
    let intent = p
        .trim_start()
        .strip_prefix("please ")
        .unwrap_or(p.trim_start());
    let question = ["explain", "what ", "why ", "how ", "summarize", "compare"]
        .iter()
        .any(|prefix| intent.starts_with(prefix));
    let execution_words = [
        "implement",
        "fix",
        "deploy",
        "publish",
        "install",
        "delete",
        "build",
        "update",
        "modify",
        "create",
        "generate",
        "write",
        "edit",
        "change",
        "remove",
        "move",
        "rename",
        "run",
        "commit",
        "push",
        "merge",
        "upgrade",
        "patch",
        "qualify",
        "import",
    ];
    let starts_execution = |mut words: &[&str]| {
        if words.first() == Some(&"please") {
            words = &words[1..];
        }
        if words.len() >= 2
            && matches!(words[0], "can" | "could" | "would" | "will")
            && words[1] == "you"
        {
            words = &words[2..];
        }
        if words.first() == Some(&"please") {
            words = &words[1..];
        }
        words
            .first()
            .is_some_and(|word| execution_words.contains(word))
    };
    let combined_execution = intent
        .split(['.', '!', '?', ';', ':', ',', '\n'])
        .any(|clause| {
            let words: Vec<_> = clause.split_whitespace().collect();
            starts_execution(&words)
                || words.iter().enumerate().any(|(i, word)| {
                    matches!(*word, "and" | "then" | "also") && starts_execution(&words[i + 1..])
                })
        });
    if question && !combined_execution {
        return (
            QualityProfile::Answer,
            "Explicit answer or explanation request".into(),
        );
    }

    if [
        "deploy",
        "publish",
        "install",
        "release",
        "migration",
        "credential",
        "payment",
    ]
    .iter()
    .any(|w| p.split(|c: char| !c.is_alphanumeric()).any(|x| x == *w))
    {
        return (
            QualityProfile::Delivery,
            "Consequential delivery or sensitive operation requested".into(),
        );
    }
    if (p.contains("skill") || p.contains("agent"))
        && ["create", "generate", "qualify", "import"]
            .iter()
            .any(|w| p.contains(w))
    {
        return (
            QualityProfile::Definition,
            "Reusable agent/skill work".into(),
        );
    }
    if [
        "explain",
        "what ",
        "why ",
        "how ",
        "summarize",
        "compare",
        "investigate",
        "review",
        "analyze",
    ]
    .iter()
    .any(|w| p.trim_start().starts_with(w))
        && !combined_execution
    {
        return (
            QualityProfile::Answer,
            "Answer or read-only investigation".into(),
        );
    }
    if (p.contains("typo") || p.contains("spelling"))
        && !["code", "behavior", "api", "security"]
            .iter()
            .any(|w| p.contains(w))
    {
        return (
            QualityProfile::MinorEdit,
            "Explicit minor text correction".into(),
        );
    }
    (
        QualityProfile::Software,
        "Execution request or ambiguous scope: conservative software checks".into(),
    )
}
pub fn requirements(profile: &QualityProfile) -> Vec<Requirement> {
    let mut pairs = vec![(
        "outcome",
        "Outcome, acceptance criteria, sources and uncertainty",
        false,
    )];
    if *profile != QualityProfile::Answer {
        pairs.extend([
            ("brief", "Bounded intent and acceptance criteria", false),
            ("artifacts", "Changed artifacts inspected", false),
            (
                "validation",
                "Relevant checks and observable behavior verified",
                false,
            ),
        ]);
    }
    if profile.rank() >= 2 {
        pairs.extend([
            ("specification", "Specification and constraints", false),
            ("plan", "Implementation plan and risk assessment", false),
            (
                "review",
                "Independent review; no unresolved blocking findings",
                true,
            ),
        ]);
    }
    let mut result: Vec<_> = pairs
        .into_iter()
        .map(|(id, label, review)| Requirement {
            id: id.into(),
            label: label.into(),
            review,
        })
        .collect();
    if *profile == QualityProfile::Definition {
        result.push(Requirement {
            id: "structure".into(),
            label: "Definition structure validated".into(),
            review: false,
        });
        for id in SCENARIOS {
            result.push(Requirement {
                id: id.into(),
                label: format!("Behavioral evaluation: {}", id.replace('_', " ")),
                review: false,
            });
        }
    }
    if *profile == QualityProfile::Delivery {
        for (id, label) in [
            ("authority", "Authorized destination and delivery scope"),
            ("recovery", "Recovery/rollback preparation"),
            (
                "postcondition",
                "Delivered artifact identity and post-action behavior",
            ),
        ] {
            result.push(Requirement {
                id: id.into(),
                label: label.into(),
                review: false,
            });
        }
    }
    result
}
pub fn stage_requirements(
    stage: &str,
    profile: &QualityProfile,
) -> Result<Vec<Requirement>, String> {
    let ids: Vec<&str> = match stage {
        "Specification" => vec!["outcome", "brief", "specification"],
        "Plan" => vec!["outcome", "plan"],
        "Builder" | "Verify" => vec!["outcome", "artifacts", "validation"],
        "Review" => vec!["outcome", "artifacts", "review"],
        "Delivery" => {
            if *profile == QualityProfile::Delivery {
                vec![
                    "outcome",
                    "artifacts",
                    "authority",
                    "recovery",
                    "postcondition",
                ]
            } else {
                vec!["outcome", "artifacts"]
            }
        }
        _ => return Err("Unknown native quality stage".into()),
    };
    Ok(requirements(&QualityProfile::Delivery)
        .into_iter()
        .filter(|r| ids.contains(&r.id.as_str()))
        .collect())
}
pub fn evaluate(task: &mut QualityTask, running: bool, execution_failed: bool) {
    task.blockers.clear();
    if task.policy_version != POLICY_VERSION || task.imported {
        task.blockers
            .push("Legacy/imported evidence requires local re-verification".into());
    }
    for req in &task.requirements {
        let latest = task.evidence.iter().rev().find(|e| {
            e.revision == task.revision && e.requirement_id == req.id && e.source != "agent_claim"
        });
        if !latest.is_some_and(|e| e.passed && (!req.review || e.source == "independent_review")) {
            task.blockers.push(format!("Required: {}", req.label));
        }
    }
    for finding in &task.findings {
        if finding.blocking && !finding.resolved {
            task.blockers
                .push(format!("Blocking finding: {}", finding.description));
        }
    }
    if running {
        task.blockers.push("Execution is still running".into());
    }
    if execution_failed {
        task.blockers
            .push("Latest execution failed or was cancelled; correction is required".into());
    }
    task.state = if task.closed {
        "closed_incomplete"
    } else if running {
        "in_progress"
    } else if execution_failed || task.findings.iter().any(|f| f.blocking && !f.resolved) {
        "blocked"
    } else if task.blockers.is_empty() {
        if task.accepted_revision == Some(task.revision) {
            "accepted"
        } else {
            "ready_for_acceptance"
        }
    } else if task.requirements.iter().filter(|r| !r.review).all(|r| {
        task.evidence
            .iter()
            .rev()
            .find(|e| {
                e.revision == task.revision && e.requirement_id == r.id && e.source != "agent_claim"
            })
            .is_some_and(|e| e.passed)
    }) && task.requirements.iter().any(|r| r.review)
    {
        "needs_review"
    } else {
        "needs_verification"
    }
    .into();
}
pub fn augment(prompt: &str) -> String {
    format!("{prompt}\n\n{BASELINE}")
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn fixture() -> QualityTask {
        QualityTask {
            id: "q".into(),
            project_id: "p".into(),
            environment_id: "e".into(),
            session_id: "s".into(),
            objective: "Fix behavior".into(),
            profile: QualityProfile::Software,
            profile_reason: "test".into(),
            stage: None,
            policy_version: POLICY_VERSION.into(),
            revision: 1,
            state: "draft".into(),
            requirements: requirements(&QualityProfile::Software),
            evidence: vec![],
            findings: vec![],
            run_ids: vec![],
            correction_count: 0,
            retry_limit: 3,
            accepted_revision: None,
            evaluation_configuration: String::new(),
            closed: false,
            imported: false,
            created_at: "now".into(),
            updated_at: "now".into(),
            blockers: vec![],
        }
    }
    #[test]
    fn completed_prose_cannot_verify() {
        let mut t = fixture();
        evaluate(&mut t, false, false);
        assert_eq!(t.state, "needs_verification");
        assert!(!t.blockers.is_empty());
    }
    #[test]
    fn claims_stale_evidence_and_failed_execution_cannot_pass() {
        let mut t = fixture();
        for r in &t.requirements {
            t.evidence.push(QualityEvidence {
                id: r.id.clone(),
                requirement_id: r.id.clone(),
                revision: 1,
                source: if r.review {
                    "independent_review"
                } else {
                    "human_verification"
                }
                .into(),
                actor: "human".into(),
                observation: "actual observation".into(),
                passed: true,
                artifacts: vec![],
                created_at: "now".into(),
            });
        }
        evaluate(&mut t, false, false);
        assert_eq!(t.state, "ready_for_acceptance");
        t.accepted_revision = Some(1);
        evaluate(&mut t, false, false);
        assert_eq!(t.state, "accepted");
        evaluate(&mut t, false, true);
        assert_eq!(t.state, "blocked");
        t.revision = 2;
        evaluate(&mut t, false, false);
        assert_eq!(t.state, "needs_verification");
        t.revision = 1;
        for e in &mut t.evidence {
            e.source = "agent_claim".into();
        }
        evaluate(&mut t, false, false);
        assert_ne!(t.state, "accepted");
    }
    #[test]
    fn conservative_profiles_and_six_scenarios() {
        assert_eq!(classify("Do this").0, QualityProfile::Software);
        assert_eq!(classify("Explain this function").0, QualityProfile::Answer);
        assert_eq!(classify("Deploy the app").0, QualityProfile::Delivery);
        assert_eq!(
            requirements(&QualityProfile::Definition)
                .iter()
                .filter(|r| SCENARIOS.contains(&r.id.as_str()))
                .count(),
            6
        );
    }

    #[test]
    fn mixed_explanations_keep_execution_requirements() {
        for prompt in [
            "Explain the bug. Fix the API.",
            "Explain this and update the code",
            "Summarize the plan; please modify the implementation",
            "Review the error, then create a regression test",
            "Investigate the issue. Patch the code.",
            "Explain the problem. Can you fix the API?",
            "Explain this and could you please update the code?",
        ] {
            assert_eq!(classify(prompt).0, QualityProfile::Software, "{prompt}");
        }
        for prompt in [
            "Explain release risks. Deploy the app.",
            "How does it work? Then install the app.",
            "Compare the options and please publish the result",
            "Explain release risks. Would you deploy the app?",
        ] {
            assert_eq!(classify(prompt).0, QualityProfile::Delivery, "{prompt}");
        }
        assert_eq!(
            classify("Explain this, then create a reusable skill").0,
            QualityProfile::Definition
        );
        for prompt in [
            "How do I deploy?",
            "Explain how to fix the API.",
            "Compare build and deployment options",
            "Please explain how to create a skill",
        ] {
            assert_eq!(classify(prompt).0, QualityProfile::Answer, "{prompt}");
        }
    }
}
