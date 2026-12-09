use std::{collections::HashMap, path::Path, time::Duration};

use chrono::Utc;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::task::JoinSet;

use crate::{
    AppState,
    application_contract::{EnvironmentState, ProviderCapability, SandboxLevel},
    claude_adapter, codex_adapter, context_guard,
    core::{
        AgentSession, CollaborationParticipant, CollaborationRun, RuntimeSession,
        StartCollaborationRequest, TaskAttachment, WebResearchMode, WorkflowArtifact,
        WorkflowTemplate, WorkflowTemplatePhase,
    },
    portable_memory, providers, start_agent_session_internal,
};

const WORKFLOW_EVENT: &str = "workflow://event";
const POLL_INTERVAL: Duration = Duration::from_millis(250);

pub fn built_in_templates() -> Vec<WorkflowTemplate> {
    vec![
        template(
            "software-delivery",
            "Software Delivery",
            "Specify, plan, build, verify, review, and deliver with explicit handoffs.",
            "sequential",
            &[
                ("specification", "single-agent", "Specification"),
                ("plan", "single-agent", "Plan"),
                ("implementation", "single-writer", "Builder"),
                ("verification", "verification", "Verify"),
                ("review", "single-agent", "Review"),
                ("delivery", "single-agent", "Delivery"),
            ],
        ),
        template(
            "model-collaboration",
            "Model Collaboration",
            "Independent responses, bounded peer review, and user-selected synthesis.",
            "peer",
            &[
                (
                    "independent",
                    "parallel-independent",
                    "Independent responses",
                ),
                ("peer-review", "peer-conversation", "Peer conversation"),
                ("synthesis", "user-selected-synthesis", "Selected synthesis"),
            ],
        ),
        template(
            "collaborative-implementation",
            "Collaborative Implementation",
            "Peer analysis followed by one designated writer and verification.",
            "peer-with-writer",
            &[
                ("analysis", "peer-conversation", "Peer analysis"),
                ("decision", "user-selected-synthesis", "Selected decision"),
                ("apply", "single-writer", "Apply result"),
                ("verification", "verification", "Verification"),
            ],
        ),
    ]
}

fn template(
    slug: &str,
    name: &str,
    description: &str,
    kind: &str,
    phases: &[(&str, &str, &str)],
) -> WorkflowTemplate {
    WorkflowTemplate {
        id: format!("builtin:{slug}"),
        project_id: None,
        slug: slug.to_string(),
        name: name.to_string(),
        description: description.to_string(),
        kind: kind.to_string(),
        state: "active".to_string(),
        revision: 1,
        phases: phases
            .iter()
            .enumerate()
            .map(
                |(position, (id, phase_kind, phase_name))| WorkflowTemplatePhase {
                    id: (*id).to_string(),
                    position: i64::try_from(position).unwrap_or(i64::MAX),
                    phase_kind: (*phase_kind).to_string(),
                    name: (*phase_name).to_string(),
                    instructions: String::new(),
                },
            )
            .collect(),
        created_at: "built-in".to_string(),
        updated_at: "built-in".to_string(),
    }
}

pub fn list_templates(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<WorkflowTemplate>, String> {
    let mut templates = built_in_templates();
    templates.extend(state.db.list_workflow_templates(Some(&project_id))?);
    Ok(templates)
}

pub fn start(
    app: AppHandle,
    state: State<'_, AppState>,
    request: StartCollaborationRequest,
) -> Result<CollaborationRun, String> {
    if !built_in_templates()
        .iter()
        .any(|template| template.slug == request.template_slug)
        && !state
            .db
            .list_workflow_templates(Some(&request.project_id))?
            .iter()
            .any(|template| template.slug == request.template_slug)
    {
        return Err("Choose an available workflow template.".to_string());
    }
    let attachments = codex_adapter::prepare_task_attachments(request.attachment_paths.clone())?;
    let project = state.db.get_project(&request.project_id)?;
    let environment = match request.environment_id.as_deref() {
        Some(environment_id) => state.db.get_environment(environment_id)?,
        None => state.db.primary_environment(&request.project_id)?,
    };
    if environment.project_id != request.project_id || environment.state != EnvironmentState::Ready
    {
        return Err("Choose a ready environment from this project.".to_string());
    }
    codex_adapter::validate_attachment_scope(&attachments, Path::new(&environment.workspace_path))?;
    for participant in &request.participants {
        let provider = providers::require_available(&participant.execution_target.provider_id)?;
        providers::require_capability(&provider, ProviderCapability::MultiAgentSupport)?;
        providers::require_capability(&provider, ProviderCapability::StructuredHandoffs)?;
        if request.approval_policy == "yolo" {
            providers::require_capability(&provider, ProviderCapability::Approvals)?;
        }
    }
    let index = context_guard::build_index(&project.id, &environment.workspace_path)?;
    state.db.save_context_index(&environment.id, &index)?;
    let decisions = state.db.active_project_decisions(&project.id)?;
    let context = context_guard::select_context_with_budget(
        &index,
        request.objective.trim(),
        &decisions,
        8,
        16_000,
    );
    let context_json = serde_json::to_string(&context).map_err(|error| {
        format!("The collaboration context snapshot could not be saved: {error}")
    })?;
    let input_json = serde_json::to_string(&attachments)
        .map_err(|error| format!("The collaboration input manifest could not be saved: {error}"))?;
    let run = state
        .db
        .create_collaboration_run(&request, &context_json, &input_json)?;
    let _ = portable_memory::sync_discussion(&state.db, &run.id, false);
    let run = state.db.get_collaboration_run(&run.id)?;
    emit_run(&app, &run);
    let run_id = run.id.clone();
    tauri::async_runtime::spawn(async move {
        if let Err(error) = drive_peer_conversation(app.clone(), run_id.clone()).await {
            let cleanup_error = release_collaboration_runtimes(&app, &run_id).await.err();
            mark_needs_attention(
                &app,
                &run_id,
                &combine_errors(&error, cleanup_error.as_deref()),
            );
        }
    });
    Ok(run)
}

pub fn select_finalizer(
    app: AppHandle,
    state: State<'_, AppState>,
    run_id: String,
    participant_id: String,
) -> Result<CollaborationRun, String> {
    let run = state.db.get_collaboration_run(&run_id)?;
    if !matches!(
        run.current_phase.as_str(),
        "synthesis-needs-attention" | "awaiting-finalizer"
    ) {
        return Err("The run is not waiting for a final synthesizer selection.".to_string());
    }
    let participant = run
        .participants
        .iter()
        .find(|participant| participant.id == participant_id)
        .ok_or_else(|| "Choose a participant from this run.".to_string())?;
    if participant.state == "failed" {
        return Err(
            "A failed participant cannot create the synthesis until it is retried.".to_string(),
        );
    }
    state
        .db
        .set_collaboration_finalizer(&run_id, &participant_id)?;
    state.db.record_collaboration_event(
        &run_id,
        "finalizer-selected",
        "synthesis",
        run.review_rounds + 1,
        Some(&participant_id),
        None,
        None,
        None,
        None,
        &format!(
            "{} was explicitly selected as the final synthesizer.",
            timeline_participant_label(participant)
        ),
    )?;
    let updated = state.db.get_collaboration_run(&run_id)?;
    emit_run(&app, &updated);
    tauri::async_runtime::spawn(async move {
        if let Err(error) = drive_synthesis(app.clone(), run_id.clone(), participant_id).await {
            let cleanup_error = release_collaboration_runtimes(&app, &run_id).await.err();
            mark_needs_attention(
                &app,
                &run_id,
                &combine_errors(&error, cleanup_error.as_deref()),
            );
        }
    });
    Ok(updated)
}

pub fn select_writer(
    app: AppHandle,
    state: State<'_, AppState>,
    run_id: String,
    participant_id: String,
) -> Result<CollaborationRun, String> {
    if state.db.machine_permission_ceiling()? == crate::application_contract::SandboxLevel::ReadOnly
    {
        return Err(
            "The writing phase needs workspace-write access, but the machine ceiling is read-only."
                .to_string(),
        );
    }
    let run = state.db.get_collaboration_run(&run_id)?;
    if run.current_phase != "awaiting-writer" {
        return Err("The workflow is not waiting for a writing participant.".to_string());
    }
    let participant = run
        .participants
        .iter()
        .find(|participant| participant.id == participant_id)
        .ok_or_else(|| "Choose a participant from this collaboration.".to_string())?;
    let profile = state
        .db
        .get_agent_profile_for_project(&run.project_id, &participant.agent_profile_id)?;
    if profile.sandbox_mode != "workspace-write" {
        return Err(
            "The selected agent is read-only and cannot be the writing participant.".to_string(),
        );
    }
    if participant.execution_target.provider_id != providers::CODEX_PROVIDER_ID {
        return Err(
            "Claude writing remains disabled until its permission bridge is available. Choose an OpenAI participant for this apply phase."
                .to_string(),
        );
    }
    state
        .db
        .set_collaboration_writer(&run_id, &participant_id)?;
    let updated = state.db.get_collaboration_run(&run_id)?;
    emit_run(&app, &updated);
    tauri::async_runtime::spawn(async move {
        if let Err(error) =
            drive_writer_and_verification(app.clone(), run_id.clone(), participant_id).await
        {
            let cleanup_error = release_collaboration_runtimes(&app, &run_id).await.err();
            mark_needs_attention(
                &app,
                &run_id,
                &combine_errors(&error, cleanup_error.as_deref()),
            );
        }
    });
    Ok(updated)
}

pub fn list_runs(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Vec<CollaborationRun>, String> {
    state.db.list_collaboration_runs(&project_id)
}

pub fn get_run(state: State<'_, AppState>, run_id: String) -> Result<CollaborationRun, String> {
    state.db.get_collaboration_run(&run_id)
}

pub fn retry_participant(
    app: AppHandle,
    state: State<'_, AppState>,
    run_id: String,
    participant_id: String,
) -> Result<CollaborationRun, String> {
    let run = state.db.get_collaboration_run(&run_id)?;
    if matches!(run.state.as_str(), "completed" | "cancelled")
        || matches!(
            run.current_phase.as_str(),
            "implementation" | "verification"
        )
    {
        return Err("This collaboration can no longer retry a participant.".to_string());
    }
    let participant = run
        .participants
        .iter()
        .find(|participant| participant.id == participant_id)
        .ok_or_else(|| "Choose a participant from this collaboration.".to_string())?;
    let interrupted = run.state == "paused"
        && matches!(
            participant.state.as_str(),
            "working" | "queued" | "interrupted"
        );
    if participant.state != "failed" && !interrupted {
        return Err(
            "Only a failed or interrupted collaboration participant can be retried.".to_string(),
        );
    }
    state
        .db
        .reset_collaboration_participant_for_retry(&run_id, &participant_id)?;
    let _ = state.db.record_collaboration_event(
        &run_id,
        "retry-started",
        &run.current_phase,
        participant.completed_rounds,
        Some(&participant_id),
        None,
        None,
        None,
        participant.active_run_id.as_deref(),
        &format!(
            "Retrying {} from the failed phase.",
            timeline_participant_label(participant)
        ),
    );
    let updated = state.db.get_collaboration_run(&run_id)?;
    emit_run(&app, &updated);
    tauri::async_runtime::spawn(async move {
        if let Err(error) =
            drive_participant_retry(app.clone(), run_id.clone(), participant_id).await
        {
            let cleanup_error = release_collaboration_runtimes(&app, &run_id).await.err();
            mark_needs_attention(
                &app,
                &run_id,
                &combine_errors(&error, cleanup_error.as_deref()),
            );
        }
    });
    Ok(updated)
}

async fn drive_peer_conversation(app: AppHandle, run_id: String) -> Result<(), String> {
    let run = app.state::<AppState>().db.get_collaboration_run(&run_id)?;
    verify_inputs(&run)?;
    app.state::<AppState>().db.record_collaboration_event(
        &run_id,
        "phase-started",
        "independent",
        0,
        None,
        None,
        None,
        None,
        None,
        "Independent analysis started for every participant.",
    )?;
    let initial = initial_prompt(&run);
    run_phase_batch(&app, &run, 0, "initial", &initial).await?;
    continue_collaboration_from_saved(app, run_id).await
}

async fn drive_participant_retry(
    app: AppHandle,
    run_id: String,
    participant_id: String,
) -> Result<(), String> {
    let run = app.state::<AppState>().db.get_collaboration_run(&run_id)?;
    verify_inputs(&run)?;
    let participant = run
        .participants
        .iter()
        .find(|participant| participant.id == participant_id)
        .cloned()
        .ok_or_else(|| "The participant is no longer available.".to_string())?;

    if !has_artifact(&run, &participant_id, "initial", 0) {
        run_participant_turn(&app, participant, 0, "initial", initial_prompt(&run)).await?;
    } else {
        let saved_rounds = run
            .artifacts
            .iter()
            .filter(|artifact| {
                artifact.participant_id.as_deref() == Some(participant_id.as_str())
                    && artifact.artifact_kind == "revision"
            })
            .map(|artifact| artifact.round)
            .max()
            .unwrap_or(0);
        app.state::<AppState>()
            .db
            .update_collaboration_participant(
                &participant_id,
                "ready",
                participant.session_id.as_deref(),
                None,
                saved_rounds,
                None,
                false,
            )?;
    }
    continue_collaboration_from_saved(app, run_id).await
}

async fn continue_collaboration_from_saved(app: AppHandle, run_id: String) -> Result<(), String> {
    let initial = app.state::<AppState>().db.get_collaboration_run(&run_id)?;
    require_complete_artifact_set(&initial, "initial", 0)?;
    for round in 1..=initial.review_rounds {
        let current = app.state::<AppState>().db.get_collaboration_run(&run_id)?;
        require_complete_artifact_set(
            &current,
            if round == 1 { "initial" } else { "revision" },
            round - 1,
        )?;
        let pending = current
            .participants
            .iter()
            .filter(|participant| !has_artifact(&current, &participant.id, "revision", round))
            .cloned()
            .collect::<Vec<_>>();
        if pending.is_empty() {
            continue;
        }
        if let Some(failed) = pending
            .iter()
            .find(|participant| participant.state == "failed")
        {
            return Err(format!(
                "{} still needs attention before peer round {round} can continue.",
                failed.agent_name
            ));
        }
        let phase = format!("peer-round-{round}");
        app.state::<AppState>()
            .db
            .set_collaboration_phase(&run_id, "running", &phase, None)?;
        app.state::<AppState>().db.record_collaboration_event(
            &run_id,
            "phase-started",
            &phase,
            round,
            None,
            None,
            None,
            None,
            None,
            &format!(
                "Peer-review round {round} of {} started from a frozen artifact set.",
                current.review_rounds
            ),
        )?;
        emit_current(&app, &run_id);
        run_peer_round(&app, &current, &pending, round).await?;
    }

    let current = app.state::<AppState>().db.get_collaboration_run(&run_id)?;
    require_complete_artifact_set(&current, "revision", current.review_rounds)?;
    let finalizer_id = current
        .finalizer_participant_id
        .clone()
        .or_else(|| {
            current
                .participants
                .first()
                .map(|participant| participant.id.clone())
        })
        .ok_or_else(|| "The collaboration has no final synthesizer.".to_string())?;
    drive_synthesis(app, run_id, finalizer_id).await
}

async fn run_phase_batch(
    app: &AppHandle,
    run: &CollaborationRun,
    round: i64,
    artifact_kind: &str,
    prompt: &str,
) -> Result<(), String> {
    let width = collaboration_concurrency_width(app, run).await;
    for chunk in run.participants.chunks(width) {
        let mut tasks = JoinSet::new();
        for participant in chunk {
            let app = app.clone();
            let participant = participant.clone();
            let prompt = prompt.to_string();
            let artifact_kind = artifact_kind.to_string();
            tasks.spawn(async move {
                run_participant_turn(&app, participant, round, &artifact_kind, prompt).await
            });
        }
        let mut errors = Vec::new();
        while let Some(result) = tasks.join_next().await {
            match result {
                Ok(Ok(())) => {}
                Ok(Err(error)) => errors.push(error),
                Err(error) => errors.push(format!("A participant task could not finish: {error}")),
            }
        }
        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }
    }
    Ok(())
}

async fn run_peer_round(
    app: &AppHandle,
    run: &CollaborationRun,
    participants: &[CollaborationParticipant],
    round: i64,
) -> Result<(), String> {
    let width = collaboration_concurrency_width(app, run).await;
    let frozen = artifacts_before_round(run, round);
    for chunk in participants.chunks(width) {
        let mut tasks = JoinSet::new();
        for participant in chunk {
            let app = app.clone();
            let participant = participant.clone();
            record_handoffs(&app, run, &participant, &frozen, round)?;
            let prompt = peer_prompt(run, &participant, round, &frozen);
            tasks.spawn(async move {
                run_participant_turn(&app, participant, round, "revision", prompt).await
            });
        }
        let mut errors = Vec::new();
        while let Some(result) = tasks.join_next().await {
            match result {
                Ok(Ok(())) => {}
                Ok(Err(error)) => errors.push(error),
                Err(error) => errors.push(format!("A peer-review task could not finish: {error}")),
            }
        }
        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }
    }
    Ok(())
}

async fn drive_synthesis(
    app: AppHandle,
    run_id: String,
    participant_id: String,
) -> Result<(), String> {
    let run = app.state::<AppState>().db.get_collaboration_run(&run_id)?;
    verify_inputs(&run)?;
    let participant = run
        .participants
        .iter()
        .find(|participant| participant.id == participant_id)
        .cloned()
        .ok_or_else(|| "The selected finalizer is no longer available.".to_string())?;
    if participant.state == "failed" {
        return Err(format!(
            "{} must be retried or replaced before final synthesis.",
            participant.agent_name
        ));
    }
    app.state::<AppState>()
        .db
        .set_collaboration_phase(&run_id, "running", "synthesis", None)?;
    app.state::<AppState>().db.record_collaboration_event(
        &run_id,
        "synthesizer-started",
        "synthesis",
        run.review_rounds + 1,
        Some(&participant.id),
        None,
        None,
        None,
        None,
        &format!(
            "{} started the final team synthesis.",
            timeline_participant_label(&participant)
        ),
    )?;
    emit_current(&app, &run_id);
    let saved_synthesis = run.artifacts.iter().any(|artifact| {
        artifact.artifact_kind == "final-synthesis"
            && artifact.participant_id.as_deref() == Some(participant.id.as_str())
    });
    if saved_synthesis {
        app.state::<AppState>()
            .db
            .update_collaboration_participant(
                &participant.id,
                "ready",
                participant.session_id.as_deref(),
                None,
                participant.completed_rounds,
                None,
                false,
            )?;
        app.state::<AppState>().db.record_collaboration_event(
            &run_id,
            "synthesis-resumed",
            "synthesis",
            run.review_rounds + 1,
            Some(&participant.id),
            None,
            None,
            run.artifacts
                .iter()
                .rev()
                .find(|artifact| {
                    artifact.artifact_kind == "final-synthesis"
                        && artifact.participant_id.as_deref() == Some(participant.id.as_str())
                })
                .map(|artifact| artifact.id.as_str()),
            None,
            "The saved final synthesis was retained; retry resumed at runtime cleanup.",
        )?;
    } else {
        let prompt = synthesis_prompt(&run, &participant);
        run_participant_turn(
            &app,
            participant.clone(),
            run.review_rounds + 1,
            "final-synthesis",
            prompt,
        )
        .await?;
    }
    let refreshed = app.state::<AppState>().db.get_collaboration_run(&run_id)?;
    let finalizer = refreshed
        .participants
        .iter()
        .find(|participant| participant.id == participant_id)
        .ok_or_else(|| "The selected finalizer is no longer available.".to_string())?;
    if finalizer.state == "failed" {
        return Err(finalizer
            .error_summary
            .clone()
            .unwrap_or_else(|| "Final synthesis failed.".to_string()));
    }
    let (state, phase) = if refreshed.template_slug == "collaborative-implementation" {
        ("waiting", "awaiting-writer")
    } else {
        ("completed", "completed")
    };
    release_collaboration_runtimes(&app, &run_id).await?;
    app.state::<AppState>()
        .db
        .set_collaboration_phase(&run_id, state, phase, None)?;
    app.state::<AppState>().db.record_collaboration_event(
        &run_id,
        if state == "completed" {
            "run-completed"
        } else {
            "phase-completed"
        },
        phase,
        run.review_rounds + 1,
        Some(&participant.id),
        None,
        None,
        refreshed
            .artifacts
            .iter()
            .rev()
            .find(|artifact| artifact.artifact_kind == "final-synthesis")
            .map(|artifact| artifact.id.as_str()),
        None,
        if state == "completed" {
            "Collaboration completed with an automatic final synthesis."
        } else {
            "Final synthesis completed; the manual writing boundary is ready."
        },
    )?;
    emit_current(&app, &run_id);
    Ok(())
}

async fn run_participant_turn(
    app: &AppHandle,
    participant: CollaborationParticipant,
    round: i64,
    artifact_kind: &str,
    prompt: String,
) -> Result<(), String> {
    let workflow_run_id = participant.workflow_run_id.clone();
    let result = run_participant_turn_inner(
        app,
        &participant,
        round,
        artifact_kind,
        prompt,
        false,
        "read-only",
    )
    .await;
    if let Err(error) = &result {
        let state = app.state::<AppState>();
        let current = state
            .db
            .get_collaboration_run(&workflow_run_id)
            .ok()
            .and_then(|run| {
                run.participants
                    .into_iter()
                    .find(|current| current.id == participant.id)
            });
        let _ = state.db.update_collaboration_participant(
            &participant.id,
            "failed",
            current
                .as_ref()
                .and_then(|participant| participant.session_id.as_deref())
                .or(participant.session_id.as_deref()),
            None,
            current
                .as_ref()
                .map(|participant| participant.completed_rounds)
                .unwrap_or(participant.completed_rounds),
            Some(error),
            true,
        );
        let _ = state.db.record_collaboration_event(
            &workflow_run_id,
            "participant-failed",
            if artifact_kind == "revision" {
                "peer-review"
            } else {
                artifact_kind
            },
            round,
            Some(&participant.id),
            None,
            None,
            None,
            current
                .as_ref()
                .and_then(|participant| participant.active_run_id.as_deref()),
            &format!(
                "{} failed: {error}",
                timeline_participant_label(&participant)
            ),
        );
    }
    emit_current(app, &workflow_run_id);
    result
}

async fn run_participant_turn_inner(
    app: &AppHandle,
    participant: &CollaborationParticipant,
    round: i64,
    artifact_kind: &str,
    prompt: String,
    force_new_session: bool,
    sandbox_mode: &str,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let run = state
        .db
        .get_collaboration_run(&participant.workflow_run_id)?;
    verify_inputs(&run)?;
    let session = if !force_new_session && participant.session_id.is_some() {
        let session_id = participant
            .session_id
            .as_deref()
            .expect("checked session id");
        let saved = state.db.get_session(session_id)?;
        if state.runtime.is_session_live(session_id).await {
            runtime_session_from_saved(saved)
        } else {
            resume_participant_session(app, state.clone(), saved).await?
        }
    } else {
        start_agent_session_internal(
            app.clone(),
            state.clone(),
            run.project_id.clone(),
            participant.agent_profile_id.clone(),
            Some(participant.execution_target.clone()),
            Some(run.id.clone()),
            Some(participant.id.clone()),
            Some(sandbox_mode.to_string()),
            Some(run.environment_id.clone()),
            Some(if run.approval_policy == "yolo" {
                crate::application_contract::ApprovalMode::AutoSafe
            } else {
                crate::application_contract::ApprovalMode::Manual
            }),
        )
        .await?
    };
    let completed_rounds = if matches!(artifact_kind, "initial" | "revision") {
        round.max(participant.completed_rounds)
    } else {
        participant.completed_rounds
    };
    state.db.update_collaboration_participant(
        &participant.id,
        "working",
        Some(&session.session_id),
        None,
        participant.completed_rounds,
        None,
        false,
    )?;
    state.db.record_collaboration_event(
        &run.id,
        "participant-dispatched",
        if artifact_kind == "revision" {
            "peer-review"
        } else if artifact_kind == "final-synthesis" {
            "synthesis"
        } else {
            "independent"
        },
        round,
        Some(&participant.id),
        None,
        None,
        None,
        None,
        &format!(
            "{} was dispatched for {}.",
            timeline_participant_label(participant),
            phase_label(artifact_kind, round)
        ),
    )?;
    emit_current(app, &run.id);
    let attachment_paths = attachment_paths(&run)?;
    let dispatch = match session.provider_id.as_str() {
        providers::CODEX_PROVIDER_ID => {
            codex_adapter::send_collaboration_task(
                app.clone(),
                state.clone(),
                session.session_id.clone(),
                prompt,
                attachment_paths,
            )
            .await?
        }
        providers::ANTHROPIC_PROVIDER_ID => {
            claude_adapter::send_task(
                app.clone(),
                state.clone(),
                session.session_id.clone(),
                prompt,
                attachment_paths,
                WebResearchMode::Disabled,
            )
            .await?
        }
        _ => return Err("The participant provider is unavailable.".to_string()),
    };
    state.db.update_collaboration_participant(
        &participant.id,
        "working",
        Some(&session.session_id),
        Some(&dispatch.run.id),
        participant.completed_rounds,
        None,
        false,
    )?;
    loop {
        let task = state.db.get_task_run(&dispatch.run.id)?;
        match task.state.as_str() {
            "completed" => break,
            "failed" | "cancelled" => {
                return Err(task
                    .error_summary
                    .unwrap_or_else(|| format!("Participant run ended as {}.", task.state)));
            }
            _ => tokio::time::sleep(POLL_INTERVAL).await,
        }
    }
    let text = state.db.run_text(&dispatch.run.id, &session.provider_id)?;
    let artifact = state.db.create_workflow_artifact(
        &run.id,
        Some(&participant.id),
        artifact_kind,
        round,
        &text,
        Some(&dispatch.run.id),
    )?;
    // The SQLite artifact is authoritative. Portable mirroring is best effort and
    // records its own retryable error without rerunning a provider.
    let _ = portable_memory::sync_discussion(&state.db, &run.id, false);
    state.db.update_collaboration_participant(
        &participant.id,
        "working",
        Some(&session.session_id),
        None,
        completed_rounds,
        None,
        false,
    )?;
    state.db.record_collaboration_event(
        &run.id,
        "artifact-saved",
        if artifact_kind == "revision" {
            "peer-review"
        } else if artifact_kind == "final-synthesis" {
            "synthesis"
        } else {
            artifact_kind
        },
        round,
        Some(&participant.id),
        None,
        None,
        Some(&artifact.id),
        Some(&dispatch.run.id),
        &format!(
            "{} saved {}.",
            timeline_participant_label(participant),
            phase_label(artifact_kind, round)
        ),
    )?;
    let capacity = state.runtime.capacity().await;
    let refreshed_run = state.db.get_collaboration_run(&run.id)?;
    let unrelated_live_sessions = capacity
        .live_sessions
        .iter()
        .filter(|runtime| {
            !refreshed_run.participants.iter().any(|participant| {
                participant.session_id.as_deref() == Some(runtime.session_id.as_str())
            })
        })
        .count();
    let retain_runtime = refreshed_run.participants.len() + unrelated_live_sessions
        <= usize::from(capacity.max_live_sessions);
    if !retain_runtime {
        close_participant_runtime(state.clone(), &session).await?;
    }
    state.db.update_collaboration_participant(
        &participant.id,
        "ready",
        Some(&session.session_id),
        None,
        completed_rounds,
        None,
        false,
    )?;
    state.db.record_collaboration_event(
        &run.id,
        "participant-completed",
        if artifact_kind == "revision" {
            "peer-review"
        } else {
            artifact_kind
        },
        round,
        Some(&participant.id),
        None,
        None,
        Some(&artifact.id),
        Some(&dispatch.run.id),
        &format!(
            "{} completed {}; its runtime {}.",
            timeline_participant_label(participant),
            phase_label(artifact_kind, round),
            if retain_runtime {
                "remains ready for the next collaboration turn"
            } else {
                "closed cleanly for capacity rotation"
            }
        ),
    )?;
    Ok(())
}

async fn drive_writer_and_verification(
    app: AppHandle,
    run_id: String,
    writer_id: String,
) -> Result<(), String> {
    let run = app.state::<AppState>().db.get_collaboration_run(&run_id)?;
    verify_inputs(&run)?;
    let writer = run
        .participants
        .iter()
        .find(|participant| participant.id == writer_id)
        .cloned()
        .ok_or_else(|| "The selected writing participant is no longer available.".to_string())?;
    let synthesis = run
        .artifacts
        .iter()
        .rev()
        .find(|artifact| artifact.artifact_kind == "final-synthesis")
        .map(|artifact| artifact.content.as_str())
        .ok_or_else(|| {
            "The final synthesis is missing, so implementation cannot begin.".to_string()
        })?;
    let prompt = format!(
        "COLLABORATION PHASE: APPLY RESULT\n\nOriginal objective:\n{}\n\nApproved synthesis:\n{}\n\nYou are the sole writing participant. Implement only the approved result, preserve unrelated work, run focused deterministic validation, and report changed files, evidence, and remaining risks. No other participant may write concurrently.",
        run.objective, synthesis
    );
    if !run
        .artifacts
        .iter()
        .any(|a| a.artifact_kind == "implementation")
    {
        run_participant_turn_inner(
            &app,
            &writer,
            run.review_rounds + 2,
            "implementation",
            prompt,
            true,
            "workspace-write",
        )
        .await?;
    }

    app.state::<AppState>()
        .db
        .set_collaboration_phase(&run_id, "running", "verification", None)?;
    emit_current(&app, &run_id);
    let refreshed = app.state::<AppState>().db.get_collaboration_run(&run_id)?;
    let verifier = refreshed
        .participants
        .iter()
        .find(|participant| participant.id != writer_id && participant.state != "failed")
        .cloned()
        .ok_or_else(|| "No independent participant is available for verification.".to_string())?;
    let implementation = refreshed
        .artifacts
        .iter()
        .rev()
        .find(|artifact| artifact.artifact_kind == "implementation")
        .map(|artifact| artifact.content.as_str())
        .unwrap_or("The writer did not provide an implementation summary.");
    let verification_prompt = format!(
        "COLLABORATION PHASE: VERIFICATION\n\nOriginal objective:\n{}\n\nApproved synthesis:\n{}\n\nWriter evidence:\n{}\n\nIndependently inspect and test the result without changing product files. Report reproducible evidence, gaps, and release readiness.",
        refreshed.objective, synthesis, implementation
    );
    if !refreshed
        .artifacts
        .iter()
        .any(|a| a.artifact_kind == "verification")
    {
        run_participant_turn_inner(
            &app,
            &verifier,
            run.review_rounds + 3,
            "verification",
            verification_prompt,
            true,
            "read-only",
        )
        .await?;
    }
    release_collaboration_runtimes(&app, &run_id).await?;
    app.state::<AppState>()
        .db
        .set_collaboration_phase(&run_id, "completed", "completed", None)?;
    emit_current(&app, &run_id);
    Ok(())
}

fn runtime_session_from_saved(session: AgentSession) -> RuntimeSession {
    RuntimeSession {
        session_id: session.id,
        project_id: session.project_id,
        provider_id: session.provider_id,
        provider_session_ref: session.provider_session_ref,
        execution_target: session.execution_target,
    }
}

async fn collaboration_concurrency_width(app: &AppHandle, run: &CollaborationRun) -> usize {
    let capacity = app.state::<AppState>().runtime.capacity().await;
    let collaboration_live_sessions = capacity
        .live_sessions
        .iter()
        .filter(|runtime| {
            run.participants.iter().any(|participant| {
                participant.session_id.as_deref() == Some(runtime.session_id.as_str())
            })
        })
        .count();
    let unrelated_live_sessions = capacity
        .live_sessions
        .len()
        .saturating_sub(collaboration_live_sessions);
    usize::from(capacity.max_live_sessions)
        .saturating_sub(unrelated_live_sessions)
        .max(1)
}

async fn resume_participant_session(
    app: &AppHandle,
    state: State<'_, AppState>,
    saved: AgentSession,
) -> Result<RuntimeSession, String> {
    let _mode_guard = crate::product_mode::begin_advanced(&state.db)?;
    let _permission_guard = state.permission_gate.lock().await;
    let provider = providers::require_available(&saved.provider_id)?;
    providers::require_capability(&provider, ProviderCapability::SessionResume)?;
    let sandbox = SandboxLevel::from_storage(&saved.sandbox_mode)?;
    if sandbox > state.db.machine_permission_ceiling()? {
        return Err(
            "This collaboration participant requires workspace-write, but the current machine ceiling is read-only. Raise the ceiling before resuming it."
                .to_string(),
        );
    }
    providers::validate_sandbox(&saved.provider_id, sandbox)?;
    let environment = state.db.get_environment(&saved.environment_id)?;
    if environment.state != EnvironmentState::Ready {
        return Err(
            "The collaboration participant's environment is not ready to resume.".to_string(),
        );
    }
    let mut last_error = None;
    for attempt in 0..4_u64 {
        let result = match saved.provider_id.as_str() {
            providers::CODEX_PROVIDER_ID => {
                codex_adapter::resume_session(
                    app.clone(),
                    state.clone(),
                    saved.clone(),
                    environment.workspace_path.clone(),
                )
                .await
            }
            providers::ANTHROPIC_PROVIDER_ID => {
                claude_adapter::resume_session(state.clone(), saved.clone()).await
            }
            _ => return Err("The participant provider is unavailable.".to_string()),
        };
        match result {
            Ok(session) => return Ok(session),
            Err(error) => {
                if state.runtime.is_session_live(&saved.id).await {
                    return Ok(runtime_session_from_saved(saved));
                }
                let retryable = error.to_lowercase().contains("active writer")
                    || error.to_lowercase().contains("already live");
                last_error = Some(error);
                if !retryable || attempt == 3 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(200 * (attempt + 1))).await;
            }
        }
    }
    Err(last_error.unwrap_or_else(|| "The participant session could not resume.".to_string()))
}

async fn close_participant_runtime(
    state: State<'_, AppState>,
    session: &RuntimeSession,
) -> Result<(), String> {
    if !state.runtime.is_session_live(&session.session_id).await {
        return Ok(());
    }
    let mut last_error = None;
    for attempt in 0..4_u64 {
        let result = match session.provider_id.as_str() {
            providers::CODEX_PROVIDER_ID => {
                codex_adapter::close_runtime_session(state.clone(), session.session_id.clone())
                    .await
                    .map(|_| ())
            }
            providers::ANTHROPIC_PROVIDER_ID => {
                claude_adapter::close_runtime_session(state.clone(), session.session_id.clone())
                    .await
                    .map(|_| ())
            }
            _ => return Err("The participant provider is unavailable.".to_string()),
        };
        match result {
            Ok(()) => return Ok(()),
            Err(error) => {
                let retryable = error.contains("working")
                    || error.contains("awaiting approval")
                    || error.contains("compaction");
                last_error = Some(error);
                if !retryable || attempt == 3 {
                    break;
                }
                tokio::time::sleep(Duration::from_millis(200 * (attempt + 1))).await;
            }
        }
    }
    Err(last_error.unwrap_or_else(|| "The participant runtime could not close.".to_string()))
}

async fn release_collaboration_runtimes(app: &AppHandle, run_id: &str) -> Result<(), String> {
    let run = app.state::<AppState>().db.get_collaboration_run(run_id)?;
    let state = app.state::<AppState>();
    let mut errors = Vec::new();
    let mut released = Vec::new();
    for participant in &run.participants {
        let Some(session_id) = participant.session_id.as_deref() else {
            continue;
        };
        if released
            .iter()
            .any(|released_id: &String| released_id == session_id)
        {
            continue;
        }
        released.push(session_id.to_string());
        let Ok(saved) = state.db.get_session(session_id) else {
            continue;
        };
        let runtime = runtime_session_from_saved(saved);
        if let Err(error) = close_participant_runtime(state.clone(), &runtime).await {
            errors.push(format!(
                "{} runtime cleanup failed: {error}",
                timeline_participant_label(participant)
            ));
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn combine_errors(primary: &str, cleanup: Option<&str>) -> String {
    cleanup
        .map(|cleanup| format!("{primary}\n{cleanup}"))
        .unwrap_or_else(|| primary.to_string())
}

fn mark_needs_attention(app: &AppHandle, run_id: &str, error: &str) {
    let state = app.state::<AppState>();
    let current = state.db.get_collaboration_run(run_id).ok();
    let phase = current
        .as_ref()
        .map(|run| match run.current_phase.as_str() {
            "synthesis" | "synthesis-needs-attention" => "synthesis-needs-attention".to_string(),
            phase if phase.starts_with("peer-round-") => format!("{phase}-needs-attention"),
            "implementation" | "verification" => format!("{}-needs-attention", run.current_phase),
            _ => "independent-needs-attention".to_string(),
        })
        .unwrap_or_else(|| "needs-attention".to_string());
    let round = current
        .as_ref()
        .and_then(|run| {
            run.current_phase
                .strip_prefix("peer-round-")
                .and_then(|round| round.parse::<i64>().ok())
        })
        .unwrap_or(0);
    let _ = state
        .db
        .set_collaboration_phase(run_id, "needs-attention", &phase, Some(error));
    let _ = state.db.record_collaboration_event(
        run_id,
        "run-needs-attention",
        &phase,
        round,
        None,
        None,
        None,
        None,
        None,
        error,
    );
    emit_current(app, run_id);
}

fn has_artifact(
    run: &CollaborationRun,
    participant_id: &str,
    artifact_kind: &str,
    round: i64,
) -> bool {
    run.artifacts.iter().any(|artifact| {
        artifact.participant_id.as_deref() == Some(participant_id)
            && artifact.artifact_kind == artifact_kind
            && artifact.round == round
    })
}

fn require_complete_artifact_set(
    run: &CollaborationRun,
    artifact_kind: &str,
    round: i64,
) -> Result<(), String> {
    let missing = run
        .participants
        .iter()
        .filter(|participant| !has_artifact(run, &participant.id, artifact_kind, round))
        .map(|participant| participant.agent_name.clone())
        .collect::<Vec<_>>();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "Waiting for {} to complete {} before the collaboration can advance.",
            missing.join(", "),
            phase_label(artifact_kind, round)
        ))
    }
}

fn initial_prompt(run: &CollaborationRun) -> String {
    format!(
        "COLLABORATION PHASE: INDEPENDENT RESPONSE\n\nObjective:\n{}\n\nImmutable input manifest:\n{}\n\nDeterministic project-context snapshot:\n{}\n\nWork independently. Do not assume what another participant will say. Produce a complete result with evidence, assumptions, and risks. Answer only this independent phase; do not simulate or pre-answer a peer round or final synthesis. This phase is read-only.",
        run.objective, run.input_snapshot_json, run.context_snapshot_json
    )
}

fn peer_prompt(
    run: &CollaborationRun,
    participant: &CollaborationParticipant,
    round: i64,
    frozen: &HashMap<String, WorkflowArtifact>,
) -> String {
    let own = frozen
        .get(&participant.id)
        .map(|artifact| artifact.content.clone())
        .unwrap_or_default();
    let peers = run
        .participants
        .iter()
        .filter(|peer| peer.id != participant.id)
        .filter_map(|peer| frozen.get(&peer.id).map(|artifact| (peer, artifact)))
        .map(|(peer, artifact)| {
            format!(
                "--- {} · {} / {} ---\n{}",
                peer.agent_name,
                peer.execution_target.provider_id,
                peer.execution_target.model_id.as_deref().unwrap_or("Auto"),
                artifact.content
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    format!(
        "COLLABORATION PHASE: PEER REVIEW ROUND {round}\n\nOriginal objective:\n{}\n\nImmutable input manifest:\n{}\n\nDeterministic project-context snapshot:\n{}\n\nYour current result:\n{}\n\nOther participants' current results:\n{}\n\nReview the other results against the original inputs. Return these headings: Agreements, Disagreements, Evidence check, Missing considerations, Revised result. Answer only round {round}; do not simulate or pre-answer a later round or final synthesis. Do not modify the workspace.",
        run.objective, run.input_snapshot_json, run.context_snapshot_json, own, peers
    )
}

fn synthesis_prompt(run: &CollaborationRun, finalizer: &CollaborationParticipant) -> String {
    let mut ordered_artifacts = run
        .artifacts
        .iter()
        .filter(|artifact| artifact.artifact_kind != "final-synthesis")
        .collect::<Vec<_>>();
    ordered_artifacts.sort_by_key(|artifact| {
        let phase = match artifact.artifact_kind.as_str() {
            "initial" => 0,
            "revision" => 1,
            _ => 2,
        };
        let participant_position = artifact
            .participant_id
            .as_deref()
            .and_then(|id| {
                run.participants
                    .iter()
                    .find(|participant| participant.id == id)
            })
            .map(|participant| participant.position)
            .unwrap_or(i64::MAX);
        (phase, artifact.round, participant_position)
    });
    let artifacts = ordered_artifacts
        .into_iter()
        .map(|artifact| {
            let participant = artifact.participant_id.as_deref().and_then(|id| {
                run.participants
                    .iter()
                    .find(|participant| participant.id == id)
            });
            format!(
                "--- {} · {} · round {} ---\n{}",
                participant
                    .map(|participant| participant.agent_name.as_str())
                    .unwrap_or("Workflow"),
                artifact.artifact_kind,
                artifact.round,
                artifact.content
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n");
    format!(
        "COLLABORATION PHASE: USER-SELECTED SYNTHESIS\n\nYou are the selected finalizer: {} using {} / {}.\n\nOriginal objective:\n{}\n\nImmutable inputs:\n{}\n\nProject-context snapshot:\n{}\n\nAll peer artifacts:\n{}\n\nWrite a new final result that resolves material disagreements, preserves supported minority concerns, distinguishes evidence from inference, and states any remaining uncertainty. Do not merely choose or concatenate one response. Use these exact Markdown headings: ## Starting question, ## Inputs reviewed, ## Agreements, ## Differences and uncertainty, ## Collaborative result, ## Suggested follow-up, and ## Continuation brief. Keep the Continuation brief under 2,000 characters and make it sufficient for a later follow-up without replaying the full transcript. This phase is read-only.",
        finalizer.agent_name,
        finalizer.execution_target.provider_id,
        finalizer
            .execution_target
            .model_id
            .as_deref()
            .unwrap_or("Auto"),
        run.objective,
        run.input_snapshot_json,
        run.context_snapshot_json,
        artifacts
    )
}

fn artifacts_before_round(run: &CollaborationRun, round: i64) -> HashMap<String, WorkflowArtifact> {
    let expected_kind = if round == 1 { "initial" } else { "revision" };
    let expected_round = round - 1;
    run.artifacts
        .iter()
        .filter(|artifact| {
            artifact.artifact_kind == expected_kind && artifact.round == expected_round
        })
        .filter_map(|artifact| {
            artifact
                .participant_id
                .as_ref()
                .map(|participant_id| (participant_id.clone(), artifact.clone()))
        })
        .collect()
}

fn record_handoffs(
    app: &AppHandle,
    run: &CollaborationRun,
    target: &CollaborationParticipant,
    frozen: &HashMap<String, WorkflowArtifact>,
    round: i64,
) -> Result<(), String> {
    for source in run
        .participants
        .iter()
        .filter(|source| source.id != target.id)
    {
        let artifact = frozen.get(&source.id).ok_or_else(|| {
            format!(
                "{} has no completed preceding result for peer round {round}.",
                source.agent_name
            )
        })?;
        app.state::<AppState>().db.record_collaboration_event(
            &run.id,
            "handoff-delivered",
            "peer-review",
            round,
            Some(&target.id),
            Some(&source.id),
            Some(&target.id),
            Some(&artifact.id),
            artifact.source_run_id.as_deref(),
            &format!(
                "{} {} delivered to {} for peer round {round}.",
                timeline_participant_label(source),
                if round == 1 {
                    "independent analysis"
                } else {
                    "preceding revision"
                },
                timeline_participant_label(target)
            ),
        )?;
    }
    Ok(())
}

fn phase_label(artifact_kind: &str, round: i64) -> String {
    match artifact_kind {
        "initial" => "independent analysis".to_string(),
        "revision" => format!("peer-review round {round}"),
        "final-synthesis" => "final synthesis".to_string(),
        other => other.replace('-', " "),
    }
}

fn timeline_participant_label(participant: &CollaborationParticipant) -> String {
    let provider = match participant.execution_target.provider_id.as_str() {
        providers::CODEX_PROVIDER_ID => "Codex",
        providers::ANTHROPIC_PROVIDER_ID => "Claude",
        other => other,
    };
    format!("{provider} ({})", participant.agent_name)
}

fn attachment_paths(run: &CollaborationRun) -> Result<Vec<String>, String> {
    let attachments: Vec<TaskAttachment> = serde_json::from_str(&run.input_snapshot_json)
        .map_err(|error| format!("The stored input manifest is invalid: {error}"))?;
    Ok(attachments
        .into_iter()
        .map(|attachment| attachment.path)
        .collect())
}

fn verify_inputs(run: &CollaborationRun) -> Result<(), String> {
    let expected: Vec<TaskAttachment> = serde_json::from_str(&run.input_snapshot_json)
        .map_err(|error| format!("The stored input manifest is invalid: {error}"))?;
    let paths = expected
        .iter()
        .map(|attachment| attachment.path.clone())
        .collect::<Vec<_>>();
    let current = codex_adapter::prepare_task_attachments(paths)?;
    if current.len() != expected.len()
        || current
            .iter()
            .zip(expected.iter())
            .any(|(current, expected)| current.sha256 != expected.sha256)
    {
        return Err(
            "An input changed after the collaboration started. Start a new run to preserve provenance."
                .to_string(),
        );
    }
    Ok(())
}

fn emit_current(app: &AppHandle, run_id: &str) {
    if let Ok(run) = app.state::<AppState>().db.get_collaboration_run(run_id) {
        emit_run(app, &run);
    }
}

fn emit_run(app: &AppHandle, run: &CollaborationRun) {
    let _ = app.emit(
        WORKFLOW_EVENT,
        json!({
            "type": "collaboration.updated",
            "emittedAt": Utc::now().to_rfc3339(),
            "run": run,
        }),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::AgentExecutionTarget;

    fn participant(id: &str, position: i64) -> CollaborationParticipant {
        CollaborationParticipant {
            id: id.to_string(),
            workflow_run_id: "run".to_string(),
            position,
            agent_profile_id: format!("profile-{id}"),
            agent_name: id.to_uppercase(),
            agent_role: "analyst".to_string(),
            agent_revision: 1,
            execution_target: AgentExecutionTarget::default(),
            effective_sandbox_mode: "read-only".to_string(),
            state: "ready".to_string(),
            session_id: None,
            active_run_id: None,
            completed_rounds: 0,
            error_summary: None,
            started_at: None,
            completed_at: None,
        }
    }

    fn artifact(
        id: &str,
        participant_id: &str,
        kind: &str,
        round: i64,
        content: &str,
    ) -> WorkflowArtifact {
        WorkflowArtifact {
            id: id.to_string(),
            workflow_run_id: "run".to_string(),
            participant_id: Some(participant_id.to_string()),
            artifact_kind: kind.to_string(),
            round,
            content: content.to_string(),
            content_sha256: "hash".to_string(),
            source_run_id: None,
            created_at: "2026-09-01T00:00:00Z".to_string(),
        }
    }

    fn collaboration_run(review_rounds: i64) -> CollaborationRun {
        CollaborationRun {
            id: "run".to_string(),
            project_id: "project".to_string(),
            environment_id: "environment".to_string(),
            template_slug: "model-collaboration".to_string(),
            template_revision: 1,
            title: "Resolve the question".to_string(),
            objective: "Resolve the question".to_string(),
            parent_run_id: None,
            continuation_brief: None,
            state: "running".to_string(),
            current_phase: "initial".to_string(),
            review_rounds,
            approval_policy: "manual".to_string(),
            finalizer_participant_id: Some("one".to_string()),
            writer_participant_id: None,
            context_snapshot_json: "{}".to_string(),
            input_snapshot_json: "[]".to_string(),
            error_summary: None,
            created_at: "2026-09-01T00:00:00Z".to_string(),
            updated_at: "2026-09-01T00:00:00Z".to_string(),
            completed_at: None,
            portable_state: "disabled".to_string(),
            portable_relative_path: None,
            portable_content_sha256: None,
            portable_synced_at: None,
            portable_error: None,
            participants: vec![participant("one", 0), participant("two", 1)],
            artifacts: Vec::new(),
            timeline: Vec::new(),
        }
    }

    #[test]
    fn built_in_templates_are_generic_and_bounded() {
        let templates = built_in_templates();
        assert_eq!(templates.len(), 3);
        assert!(
            templates
                .iter()
                .any(|template| template.slug == "model-collaboration")
        );
        assert!(
            !templates
                .iter()
                .any(|template| template.name.to_lowercase().contains("lawyer"))
        );
        assert!(
            templates
                .iter()
                .flat_map(|template| &template.phases)
                .all(|phase| {
                    matches!(
                        phase.phase_kind.as_str(),
                        "single-agent"
                            | "parallel-independent"
                            | "peer-conversation"
                            | "user-selected-synthesis"
                            | "single-writer"
                            | "verification"
                    )
                })
        );
    }

    #[test]
    fn peer_rounds_use_only_the_complete_preceding_artifact_set() {
        let mut run = collaboration_run(2);
        assert!(
            initial_prompt(&run)
                .contains("do not simulate or pre-answer a peer round or final synthesis")
        );
        run.artifacts = vec![
            artifact("two-initial", "two", "initial", 0, "TWO INITIAL"),
            artifact("one-initial", "one", "initial", 0, "ONE INITIAL"),
            artifact("one-round-one", "one", "revision", 1, "ROUND ONE LEAK"),
        ];

        let round_one = artifacts_before_round(&run, 1);
        let prompt = peer_prompt(&run, &run.participants[1], 1, &round_one);
        assert!(prompt.contains("ONE INITIAL"));
        assert!(prompt.contains("TWO INITIAL"));
        assert!(!prompt.contains("ROUND ONE LEAK"));
        assert!(prompt.contains("Answer only round 1"));

        run.artifacts.push(artifact(
            "two-round-one",
            "two",
            "revision",
            1,
            "TWO ROUND ONE",
        ));
        let round_two = artifacts_before_round(&run, 2);
        let prompt = peer_prompt(&run, &run.participants[0], 2, &round_two);
        assert!(prompt.contains("ROUND ONE LEAK"));
        assert!(prompt.contains("TWO ROUND ONE"));
        assert!(!prompt.contains("ONE INITIAL"));
        assert!(prompt.contains("Answer only round 2"));
    }

    #[test]
    fn one_two_and_three_rounds_require_one_revision_per_participant() {
        for rounds in 1..=3 {
            let mut run = collaboration_run(rounds);
            run.artifacts.extend([
                artifact("one-initial", "one", "initial", 0, "one"),
                artifact("two-initial", "two", "initial", 0, "two"),
            ]);
            for round in 1..=rounds {
                run.artifacts.push(artifact(
                    &format!("one-{round}"),
                    "one",
                    "revision",
                    round,
                    "one revision",
                ));
                assert!(require_complete_artifact_set(&run, "revision", round).is_err());
                run.artifacts.push(artifact(
                    &format!("two-{round}"),
                    "two",
                    "revision",
                    round,
                    "two revision",
                ));
                require_complete_artifact_set(&run, "revision", round)
                    .expect("both participants completed the round");
            }
        }
    }

    #[test]
    fn synthesis_orders_artifacts_by_round_then_participant() {
        let mut run = collaboration_run(1);
        run.artifacts = vec![
            artifact("two-revision", "two", "revision", 1, "TWO REVISION"),
            artifact("one-revision", "one", "revision", 1, "ONE REVISION"),
            artifact("two-initial", "two", "initial", 0, "TWO INITIAL"),
            artifact("one-initial", "one", "initial", 0, "ONE INITIAL"),
        ];
        let prompt = synthesis_prompt(&run, &run.participants[0]);
        let positions = ["ONE INITIAL", "TWO INITIAL", "ONE REVISION", "TWO REVISION"]
            .map(|marker| prompt.find(marker).expect("artifact marker in prompt"));
        assert!(
            positions
                .windows(2)
                .all(|positions| positions[0] < positions[1])
        );
    }
}

/// Resume an evidence-blocked phase from durable artifacts; never replay a saved turn.
pub fn resume_quality(
    app: AppHandle,
    state: State<'_, AppState>,
    run_id: String,
) -> Result<CollaborationRun, String> {
    let run = state.db.get_collaboration_run(&run_id)?;
    if run.state != "needs-attention" {
        return Err("This discussion is not waiting for quality review".into());
    }
    if !run
        .error_summary
        .as_deref()
        .is_some_and(|e| e.contains("Quality gate"))
    {
        return Err("Resolve the reported execution failure using its retry action".into());
    }
    for artifact in &run.artifacts {
        if let Some(id) = &artifact.source_run_id {
            state.db.quality_require_run(id, false)?;
        }
    }
    state
        .db
        .set_collaboration_phase(&run_id, "running", "quality-resume", None)?;
    let result = state.db.get_collaboration_run(&run_id)?;
    tokio::spawn(async move {
        let next = if run.current_phase.starts_with("implementation")
            || run.current_phase.starts_with("verification")
        {
            if let Some(writer) = run.writer_participant_id {
                drive_writer_and_verification(app.clone(), run_id.clone(), writer).await
            } else {
                Err("Select the authorized writer".into())
            }
        } else if run.current_phase.starts_with("synthesis")
            || run
                .artifacts
                .iter()
                .any(|a| a.artifact_kind == "final-synthesis")
        {
            if let Some(finalizer) = run.finalizer_participant_id {
                drive_synthesis(app.clone(), run_id.clone(), finalizer).await
            } else {
                continue_collaboration_from_saved(app.clone(), run_id.clone()).await
            }
        } else {
            continue_collaboration_from_saved(app.clone(), run_id.clone()).await
        };
        if let Err(error) = next {
            mark_needs_attention(&app, &run_id, &error);
        }
        emit_current(&app, &run_id);
    });
    Ok(result)
}
