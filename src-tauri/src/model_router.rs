use chrono::Utc;

use crate::{
    core::{
        AgentExecutionTarget, ContextSelection, RoutingDecision, RoutingTier, RuntimeModel,
        SessionRoutingLock, TaskAttachment,
    },
    skill_router,
};

pub const ROUTING_POLICY_VERSION: &str = "2026-09-16";

const RISK_SIGNALS: &[&str] = &[
    "authentication",
    "authorization",
    "permission",
    "credential",
    "secret",
    "encryption",
    "security",
    "vulnerabilit",
    "payment",
    "billing",
    "migration",
    "schema",
    "production",
    "destructive",
    "deletion",
    "delete",
    "data loss",
];

const COMPLEXITY_SIGNALS: &[&str] = &[
    "architecture",
    "refactor",
    "concurrency",
    "race condition",
    "deadlock",
    "flaky",
    "root cause",
    "diagnos",
    "performance",
    "multi-module",
    "cross-cutting",
];

const SIMPLE_SIGNALS: &[&str] = &[
    "typo",
    "copy",
    "wording",
    "readme",
    "documentation",
    "formatting",
    "linting",
    "rename",
    "explanation",
    "summary",
    "comment",
    "what is",
    "what are",
    "who is",
    "who was",
    "tell me about",
    "define ",
    "explain ",
];

pub fn decide(
    prompt: &str,
    attachments: &[TaskAttachment],
    context: &ContextSelection,
    requested_override: Option<RoutingTier>,
    catalog: &[RuntimeModel],
    catalog_revision: &str,
) -> RoutingDecision {
    let normalized = prompt.to_lowercase();
    let has_risk = RISK_SIGNALS
        .iter()
        .any(|signal| normalized.contains(signal));
    let complexity_count = COMPLEXITY_SIGNALS
        .iter()
        .filter(|signal| normalized.contains(**signal))
        .count();
    let has_simple = SIMPLE_SIGNALS
        .iter()
        .any(|signal| normalized.contains(signal));
    let alignment_requested = skill_router::requests_alignment(prompt);
    let large_context = context.selected_files.len() >= 6 && context.estimated_tokens >= 16_000;

    let (recommended_tier, reason) = if has_risk {
        (
            RoutingTier::Deep,
            if complexity_count > 0 {
                "Security-sensitive multi-file change"
            } else {
                "Risk-sensitive task"
            },
        )
    } else if alignment_requested {
        (RoutingTier::Deep, "Intent alignment before action")
    } else if complexity_count >= 2 {
        (RoutingTier::Deep, "Complex cross-cutting work")
    } else if large_context {
        (RoutingTier::Deep, "Large multi-file context")
    } else if has_simple
        && complexity_count == 0
        && context.selected_files.len() <= 2
        && context.estimated_tokens <= 4_000
    {
        (RoutingTier::Economy, "Simple focused task")
    } else {
        (RoutingTier::Balanced, "Balanced for this task")
    };

    let resolved_tier = requested_override.unwrap_or(recommended_tier);
    let default_model = catalog
        .iter()
        .find(|model| model.is_default)
        .or_else(|| catalog.first());
    let needs_image = attachments
        .iter()
        .any(|attachment| attachment.kind == "image");
    let mut reasons = vec![reason.to_string()];
    if requested_override.is_some() {
        reasons.push(format!("One-run {} override", resolved_tier.as_str()));
    }

    let routing_available = !catalog.is_empty();
    let candidates: &[&str] = match resolved_tier {
        RoutingTier::Economy => &["gpt-5.6-luna", "gpt-5.6-terra"],
        RoutingTier::Balanced => &["gpt-5.6-terra", "gpt-5.6-sol"],
        RoutingTier::Deep => &["gpt-6-astra", "gpt-5.6-sol"],
    };
    let preferred_id = candidates[0];
    let selected = candidates
        .iter()
        .filter_map(|id| catalog.iter().find(|model| model.id == *id))
        .find(|model| !needs_image || supports_modality(model, "image"))
        .or_else(|| {
            default_model.filter(|model| !needs_image || supports_modality(model, "image"))
        });

    if let Some(model) = selected {
        if model.id != preferred_id {
            reasons.push(if needs_image {
                "Selected a compatible model for image input".to_string()
            } else {
                format!(
                    "Preferred model {preferred_id} unavailable; using {}",
                    model.id
                )
            });
        }
    } else if catalog.is_empty() {
        reasons.push("Live model catalog unavailable; using provider default".to_string());
    } else {
        reasons.push("No catalog model supports all task inputs".to_string());
    }

    let desired_effort = match resolved_tier {
        RoutingTier::Economy => "low",
        RoutingTier::Balanced => "medium",
        RoutingTier::Deep => "high",
    };
    let effort =
        selected.and_then(|model| nearest_effort(desired_effort, &model.supported_efforts));
    if effort
        .as_deref()
        .is_some_and(|actual| actual != desired_effort)
    {
        reasons.push(format!(
            "{desired_effort} effort unavailable; used {}",
            effort.as_deref().unwrap_or("provider default")
        ));
    }

    RoutingDecision {
        run_id: None,
        policy_version: ROUTING_POLICY_VERSION.to_string(),
        requested_override,
        recommended_tier,
        resolved_tier,
        model_id: selected.map(|model| model.id.clone()),
        model_display_name: selected
            .map(|model| model.display_name.clone())
            .unwrap_or_else(|| "Provider default".to_string()),
        effort,
        baseline_model_id: default_model.map(|model| model.id.clone()),
        baseline_model_display_name: default_model.map(|model| model.display_name.clone()),
        reasons,
        routing_available,
        rerouted_from_model_id: None,
        rerouted_to_model_id: None,
        reroute_reason: None,
        catalog_revision: catalog_revision.to_string(),
        created_at: Utc::now().to_rfc3339(),
    }
}

pub fn catalog_revision(models: &[RuntimeModel]) -> String {
    if models.is_empty() {
        return "unavailable".to_string();
    }
    models
        .iter()
        .map(|model| format!("{}:{}", model.id, model.supported_efforts.join("/")))
        .collect::<Vec<_>>()
        .join("|")
}

/// Resolve explicit targets and saved session choices before persisting or dispatching a run.
/// A routing policy upgrade must not silently change an existing conversation's model.
pub fn resolve_execution_target(
    mut decision: RoutingDecision,
    target: &AgentExecutionTarget,
    routing_lock: Option<&SessionRoutingLock>,
    attachments: &[TaskAttachment],
    catalog: &[RuntimeModel],
) -> Result<RoutingDecision, String> {
    if target.model_policy == "pinned" {
        let id = target
            .model_id
            .as_deref()
            .ok_or_else(|| "The pinned OpenAI target does not name a model.".to_string())?;
        let model = catalog.iter().find(|model| model.id == id).ok_or_else(|| format!(
            "The pinned OpenAI model `{id}` is not available in the current Codex catalog. No fallback was selected. Refresh the model list or choose another target."
        ))?;
        decision.model_id = Some(model.id.clone());
        decision.model_display_name = model.display_name.clone();
        decision.effort = target
            .reasoning_effort
            .clone()
            .or_else(|| model.supported_efforts.first().cloned());
        decision.reasons = vec!["Using the explicitly selected model".to_string()];
    } else if let Some(locked) = routing_lock {
        decision.resolved_tier = locked.tier;
        decision.model_id = locked.model_id.clone();
        decision.model_display_name = locked.model_display_name.clone();
        decision.effort = locked.effort.clone();
        decision.reasons = vec![format!(
            "Session {} selection · {}",
            locked.source, locked.reason
        )];
    } else if target.reasoning_effort.is_some() {
        decision.effort = target.reasoning_effort.clone();
    }

    if let Some(id) = decision.model_id.as_deref() {
        let model = catalog.iter().find(|model| model.id == id).ok_or_else(|| format!(
            "The saved OpenAI model `{id}` is no longer available in the current Codex catalog. Choose another target before continuing; no fallback was selected."
        ))?;
        if attachments
            .iter()
            .any(|attachment| attachment.kind == "image")
            && !supports_modality(model, "image")
        {
            return Err(format!(
                "The selected OpenAI model `{id}` does not support image input. Choose an image-capable model or remove the image."
            ));
        }
        let previous_effort = decision.effort.clone();
        decision.effort = validate_effort(model, decision.effort.as_deref())?;
        if decision.effort != previous_effort {
            decision.reasons.push(format!(
                "{id} uses low reasoning instead of {}",
                previous_effort.as_deref().unwrap_or("Auto")
            ));
        }
    } else if !catalog.is_empty() && routing_lock.is_none() {
        return Err("No catalog model supports all task inputs. Choose another model or remove the unsupported attachment.".to_string());
    }
    Ok(decision)
}

pub fn validate_effort(
    model: &RuntimeModel,
    effort: Option<&str>,
) -> Result<Option<String>, String> {
    let effort = match (model.id.as_str(), effort) {
        ("gpt-6-astra", Some("none" | "minimal")) => Some("low"),
        (_, effort) => effort,
    };
    if let Some(effort) = effort {
        if !model.supported_efforts.is_empty()
            && !model
                .supported_efforts
                .iter()
                .any(|supported| supported == effort)
        {
            return Err(format!(
                "The selected OpenAI model `{}` does not support `{effort}` reasoning effort. Choose a supported effort or Auto.",
                model.id
            ));
        }
    }
    Ok(effort.map(str::to_string))
}

fn supports_modality(model: &RuntimeModel, modality: &str) -> bool {
    model.input_modalities.is_empty()
        || model
            .input_modalities
            .iter()
            .any(|candidate| candidate.eq_ignore_ascii_case(modality))
}

fn nearest_effort(desired: &str, supported: &[String]) -> Option<String> {
    if supported.is_empty() {
        return Some(desired.to_string());
    }
    if supported.iter().any(|effort| effort == desired) {
        return Some(desired.to_string());
    }
    let order = [
        "none", "minimal", "low", "medium", "high", "xhigh", "max", "ultra",
    ];
    let desired_index = order
        .iter()
        .position(|effort| *effort == desired)
        .unwrap_or(3);
    supported
        .iter()
        .min_by_key(|effort| {
            order
                .iter()
                .position(|candidate| candidate == effort)
                .map(|index| index.abs_diff(desired_index))
                .unwrap_or(usize::MAX)
        })
        .cloned()
}

#[cfg(test)]
mod tests {
    use crate::core::{ContextSelection, RoutingTier, RuntimeModel};

    use super::{decide, nearest_effort, resolve_execution_target};
    use crate::core::{AgentExecutionTarget, SessionRoutingLock, TaskAttachment};

    fn context(files: usize, tokens: i64) -> ContextSelection {
        ContextSelection {
            strategy: "test".into(),
            index_revision: "1".into(),
            indexed_at: "now".into(),
            candidate_files: 10,
            candidate_bytes: 100_000,
            candidate_decisions: 0,
            selected_files: (0..files)
                .map(|index| crate::core::ContextFileSelection {
                    path: format!("src/{index}.rs"),
                    language: "rust".into(),
                    size_bytes: 100,
                    score: 1,
                    reasons: vec![],
                })
                .collect(),
            selected_decisions: vec![],
            selected_bytes: 100,
            decision_characters: 0,
            estimated_tokens: tokens,
            file_limit: 8,
            token_budget: 24_000,
            budget_limited: false,
            reduction_percent: 90.0,
            truncated: false,
            manifest: String::new(),
        }
    }

    fn catalog() -> Vec<RuntimeModel> {
        [
            ("gpt-5.6-luna", "GPT-5.6 Luna", false),
            ("gpt-5.6-terra", "GPT-5.6 Terra", true),
            ("gpt-5.6-sol", "GPT-5.6 Sol", false),
        ]
        .into_iter()
        .map(|(id, name, is_default)| RuntimeModel {
            id: id.into(),
            display_name: name.into(),
            description: String::new(),
            is_default,
            input_modalities: vec!["text".into(), "image".into()],
            supported_efforts: vec!["low".into(), "medium".into(), "high".into(), "xhigh".into()],
        })
        .collect()
    }

    fn astra_catalog() -> Vec<RuntimeModel> {
        let mut models = catalog();
        models.push(RuntimeModel {
            id: "gpt-6-astra".into(),
            display_name: "GPT-6 Astra".into(),
            description: String::new(),
            is_default: false,
            input_modalities: vec!["text".into(), "image".into()],
            supported_efforts: ["low", "medium", "high", "xhigh", "max"]
                .into_iter()
                .map(str::to_string)
                .collect(),
        });
        models
    }

    fn deep_decision(models: &[RuntimeModel]) -> crate::core::RoutingDecision {
        decide(
            "Review authentication",
            &[],
            &context(2, 3000),
            None,
            models,
            "test",
        )
    }

    fn saved_sol() -> SessionRoutingLock {
        SessionRoutingLock {
            tier: RoutingTier::Deep,
            model_id: Some("gpt-5.6-sol".into()),
            model_display_name: "GPT-5.6 Sol".into(),
            effort: Some("xhigh".into()),
            source: "Auto".into(),
            reason: "Risk-sensitive task".into(),
            locked_at: "before-migration".into(),
        }
    }

    #[test]
    fn astra_is_preferred_only_for_deep_work_with_explicit_sol_fallback() {
        let models = astra_catalog();
        let deep = deep_decision(&models);
        assert_eq!(deep.model_id.as_deref(), Some("gpt-6-astra"));
        assert_eq!(deep.effort.as_deref(), Some("high"));
        for (tier, id) in [
            (RoutingTier::Economy, "gpt-5.6-luna"),
            (RoutingTier::Balanced, "gpt-5.6-terra"),
        ] {
            assert_eq!(
                decide("Task", &[], &context(1, 500), Some(tier), &models, "test")
                    .model_id
                    .as_deref(),
                Some(id)
            );
        }
        let fallback = deep_decision(&catalog());
        assert_eq!(fallback.model_id.as_deref(), Some("gpt-5.6-sol"));
        assert!(
            fallback
                .reasons
                .iter()
                .any(|reason| reason.contains("gpt-6-astra unavailable; using gpt-5.6-sol"))
        );
    }

    #[test]
    fn existing_session_keeps_model_and_effort_after_policy_upgrade() {
        let models = astra_catalog();
        let target = AgentExecutionTarget::default();
        let locked = resolve_execution_target(
            deep_decision(&models),
            &target,
            Some(&saved_sol()),
            &[],
            &models,
        )
        .unwrap();
        assert_eq!(locked.model_id.as_deref(), Some("gpt-5.6-sol"));
        assert_eq!(locked.effort.as_deref(), Some("xhigh"));
        assert!(locked.reasons[0].contains("Session Auto selection"));
        // A deliberate tier change clears the lock at the caller.
        let changed =
            resolve_execution_target(deep_decision(&models), &target, None, &[], &models).unwrap();
        assert_eq!(changed.model_id.as_deref(), Some("gpt-6-astra"));
        let missing = models
            .into_iter()
            .filter(|model| model.id != "gpt-5.6-sol")
            .collect::<Vec<_>>();
        let error = resolve_execution_target(
            deep_decision(&missing),
            &target,
            Some(&saved_sol()),
            &[],
            &missing,
        )
        .unwrap_err();
        assert!(error.contains("no fallback was selected"));
    }

    #[test]
    fn explicit_pins_win_and_unavailable_astra_never_falls_back() {
        let models = astra_catalog();
        let mut target = AgentExecutionTarget {
            model_policy: "pinned".into(),
            model_id: Some("gpt-6-astra".into()),
            reasoning_effort: Some("max".into()),
            ..Default::default()
        };
        let pinned = resolve_execution_target(
            deep_decision(&models),
            &target,
            Some(&saved_sol()),
            &[],
            &models,
        )
        .unwrap();
        assert_eq!(pinned.model_id.as_deref(), Some("gpt-6-astra"));
        assert_eq!(pinned.effort.as_deref(), Some("max"));
        assert!(
            resolve_execution_target(deep_decision(&catalog()), &target, None, &[], &catalog())
                .unwrap_err()
                .contains("No fallback was selected")
        );
        target.model_id = Some("gpt-5.6-terra".into());
        target.reasoning_effort = Some("medium".into());
        let pinned =
            resolve_execution_target(deep_decision(&models), &target, None, &[], &models).unwrap();
        assert_eq!(pinned.model_id.as_deref(), Some("gpt-5.6-terra"));
        assert!(
            !pinned
                .reasons
                .iter()
                .any(|reason| reason.contains("fallback"))
        );
    }

    #[test]
    fn validates_final_effort_and_migrates_legacy_astra_effort() {
        let models = astra_catalog();
        for effort in ["none", "minimal"] {
            let target = AgentExecutionTarget {
                reasoning_effort: Some(effort.into()),
                ..Default::default()
            };
            let resolved =
                resolve_execution_target(deep_decision(&models), &target, None, &[], &models)
                    .unwrap();
            assert_eq!(resolved.effort.as_deref(), Some("low"));
            assert!(
                resolved
                    .reasons
                    .iter()
                    .any(|reason| reason.contains("uses low reasoning"))
            );
        }
        let target = AgentExecutionTarget {
            reasoning_effort: Some("unsupported".into()),
            ..Default::default()
        };
        assert!(
            resolve_execution_target(deep_decision(&models), &target, None, &[], &models)
                .unwrap_err()
                .contains("does not support")
        );
        assert_eq!(
            nearest_effort("high", &["max".into(), "low".into()]).as_deref(),
            Some("max")
        );
    }

    #[test]
    fn image_input_is_checked_against_the_saved_model() {
        let mut models = astra_catalog();
        models
            .iter_mut()
            .find(|model| model.id == "gpt-5.6-sol")
            .unwrap()
            .input_modalities = vec!["text".into()];
        let image = TaskAttachment {
            kind: "image".into(),
            path: "test.png".into(),
            name: "test.png".into(),
            size_bytes: 1,
            sha256: "test".into(),
        };
        assert!(
            resolve_execution_target(
                deep_decision(&models),
                &AgentExecutionTarget::default(),
                Some(&saved_sol()),
                &[image],
                &models
            )
            .unwrap_err()
            .contains("does not support image")
        );
    }

    #[test]
    fn routes_simple_balanced_and_risky_tasks() {
        let models = catalog();
        assert_eq!(
            decide("Fix README typo", &[], &context(1, 500), None, &models, "1").recommended_tier,
            RoutingTier::Economy
        );
        assert_eq!(
            decide(
                "Build the settings form",
                &[],
                &context(2, 3_000),
                None,
                &models,
                "1"
            )
            .recommended_tier,
            RoutingTier::Balanced
        );
        assert_eq!(
            decide(
                "Fix authentication permissions",
                &[],
                &context(2, 3_000),
                None,
                &models,
                "1"
            )
            .recommended_tier,
            RoutingTier::Deep
        );
    }

    #[test]
    fn override_and_catalog_fallback_are_explicit() {
        let decision = decide(
            "Fix README typo",
            &[],
            &context(1, 500),
            Some(RoutingTier::Deep),
            &catalog(),
            "1",
        );
        assert_eq!(decision.recommended_tier, RoutingTier::Economy);
        assert_eq!(decision.resolved_tier, RoutingTier::Deep);
        assert_eq!(decision.model_id.as_deref(), Some("gpt-5.6-sol"));

        let unavailable = decide("Do work", &[], &context(1, 500), None, &[], "unavailable");
        assert!(!unavailable.routing_available);
        assert_eq!(unavailable.model_id, None);
    }

    #[test]
    fn large_context_and_multiple_complexity_signals_route_deep() {
        assert_eq!(
            decide(
                "Refactor architecture",
                &[],
                &context(2, 2_000),
                None,
                &catalog(),
                "1"
            )
            .recommended_tier,
            RoutingTier::Deep
        );
        assert_eq!(
            decide(
                "Review implementation",
                &[],
                &context(6, 16_000),
                None,
                &catalog(),
                "1"
            )
            .recommended_tier,
            RoutingTier::Deep
        );
    }

    #[test]
    fn explicit_alignment_gate_routes_to_deep_reasoning() {
        let decision = decide(
            "Give me your thoughts before moving forward. Do not code yet.",
            &[],
            &context(1, 500),
            None,
            &catalog(),
            "1",
        );
        assert_eq!(decision.recommended_tier, RoutingTier::Deep);
        assert_eq!(decision.model_id.as_deref(), Some("gpt-5.6-sol"));
        assert_eq!(decision.reasons[0], "Intent alignment before action");
    }
}
