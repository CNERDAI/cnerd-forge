use super::*;
use crate::quality::{
    self as policy, ArtifactIdentity, QualityEvidence, QualityFinding, QualityProfile, QualityTask,
};

pub(super) fn initialize(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS quality_tasks (
      id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      session_id TEXT NOT NULL REFERENCES agent_sessions(id) ON DELETE CASCADE,
      document TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS quality_runs (
      run_id TEXT PRIMARY KEY REFERENCES task_runs(id) ON DELETE CASCADE,
      task_id TEXT NOT NULL REFERENCES quality_tasks(id) ON DELETE CASCADE);
      CREATE TABLE IF NOT EXISTS quality_stage_sessions (session_id TEXT PRIMARY KEY REFERENCES agent_sessions(id) ON DELETE CASCADE, step_id TEXT NOT NULL REFERENCES workflow_steps(id) ON DELETE CASCADE, prompt TEXT NOT NULL);
      CREATE TABLE IF NOT EXISTS definition_qualifications (
      id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
      task_id TEXT NOT NULL REFERENCES quality_tasks(id) ON DELETE CASCADE,
      task_revision INTEGER NOT NULL, definition_path TEXT NOT NULL, fingerprint TEXT NOT NULL,
      execution_configuration TEXT NOT NULL, suite_version TEXT NOT NULL,
      policy_version TEXT NOT NULL, created_at TEXT NOT NULL);
      CREATE INDEX IF NOT EXISTS quality_session_idx ON quality_tasks(session_id);",
        )
        .map_err(db_error)
}
pub(super) fn create_for_run(
    connection: &Connection,
    run: &TaskRun,
    project_id: &str,
) -> Result<(), String> {
    let environment_id: String = connection
        .query_row(
            "SELECT environment_id FROM agent_sessions WHERE id=?1",
            [&run.session_id],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    // Sessions group continuing work until explicitly closed/accepted or a new objective is chosen.
    let previous: Option<String> = connection
        .query_row(
            "SELECT document FROM quality_tasks WHERE session_id=?1 ORDER BY rowid DESC LIMIT 1",
            [&run.session_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    let collaboration_stage: bool = connection
        .query_row(
            "SELECT workflow_run_id IS NOT NULL FROM agent_sessions WHERE id=?1",
            [&run.session_id],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    let (profile, reason) = policy::classify(&run.prompt);
    let mut task = previous
        .and_then(|s| serde_json::from_str::<QualityTask>(&s).ok())
        .filter(|t| {
            !collaboration_stage && !t.closed && t.accepted_revision.is_none() && !t.imported
        })
        .unwrap_or_else(|| QualityTask {
            id: Uuid::new_v4().to_string(),
            project_id: project_id.into(),
            environment_id,
            session_id: run.session_id.clone(),
            objective: run.prompt.clone(),
            profile: profile.clone(),
            profile_reason: reason.clone(),
            stage: None,
            policy_version: policy::POLICY_VERSION.into(),
            revision: 0,
            state: "draft".into(),
            requirements: policy::requirements(&profile),
            evidence: vec![],
            findings: vec![],
            run_ids: vec![],
            correction_count: 0,
            retry_limit: 3,
            accepted_revision: None,
            evaluation_configuration: String::new(),
            closed: false,
            imported: false,
            created_at: now(),
            updated_at: now(),
            blockers: vec![],
        });
    if profile.rank() > task.profile.rank() {
        task.profile = profile;
        task.profile_reason = reason;
        for requirement in policy::requirements(&task.profile) {
            if !task.requirements.iter().any(|r| r.id == requirement.id) {
                task.requirements.push(requirement);
            }
        }
    }
    let lower = run.prompt.to_lowercase();
    if (lower.contains("skill") || lower.contains("agent"))
        && ["create", "generate", "qualify", "import"]
            .iter()
            .any(|w| lower.contains(w))
    {
        for r in policy::requirements(&QualityProfile::Definition) {
            if !task.requirements.iter().any(|x| x.id == r.id) {
                task.requirements.push(r);
            }
        }
    }
    task.revision += 1;
    task.accepted_revision = None;
    task.run_ids.push(run.id.clone());
    task.updated_at = now();
    policy::evaluate(&mut task, true, false);
    save(connection, &task)?;
    connection
        .execute(
            "INSERT INTO quality_runs(run_id,task_id) VALUES(?1,?2)",
            params![run.id, task.id],
        )
        .map_err(db_error)?;
    Ok(())
}
// Stage requirements are selected from persisted workflow metadata, never prompt text.
pub(super) fn attach_stage(
    c: &Connection,
    run_id: &str,
    stage: &str,
    objective: &str,
) -> Result<(), String> {
    let id: Option<String> = c
        .query_row(
            "SELECT task_id FROM quality_runs WHERE run_id=?1",
            [run_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    let Some(id) = id else {
        return Ok(());
    }; // Historical runs remain unassessed.
    let mut task = load(c, &id)?;
    if task.run_ids.len() != 1 || !task.evidence.is_empty() {
        return Err("A workflow stage needs a fresh quality task".into());
    }
    let definition_work = task.requirements.iter().any(|r| r.id == "activation");
    task.stage = Some(stage.into());
    task.profile = policy::classify(objective).0;
    task.requirements = policy::stage_requirements(stage, &task.profile)?;
    if definition_work && stage == "Verify" {
        for r in policy::requirements(&QualityProfile::Definition) {
            if !task.requirements.iter().any(|current| current.id == r.id) {
                task.requirements.push(r);
            }
        }
    }
    // A correction is a new attempt, not permission to discard the prior stage's contract.
    let prior: Option<String> = c.query_row("SELECT qr.task_id FROM quality_stage_sessions qs JOIN workflow_step_attempts a ON a.step_id=qs.step_id JOIN quality_runs qr ON qr.run_id=a.run_id WHERE qs.session_id=?1 AND a.run_id!=?2 ORDER BY a.rowid DESC LIMIT 1",params![task.session_id,run_id],|r|r.get(0)).optional().map_err(db_error)?;
    if let Some(prior_id) = prior {
        let previous = load(c, &prior_id)?;
        task.revision = task.revision.max(previous.revision + 1);
        task.correction_count = previous.correction_count;
        for requirement in previous.requirements {
            if !task.requirements.iter().any(|r| r.id == requirement.id) {
                task.requirements.push(requirement);
            }
        }
        task.findings = previous.findings;
        task.evidence = previous.evidence;
        task.evidence.push(QualityEvidence {
            id: Uuid::new_v4().to_string(), requirement_id: "decision:lineage".into(),
            revision: task.revision, source: "native_record".into(), actor: "forge".into(),
            observation: format!("Correction continues quality task {prior_id}; prior checks require renewal and unresolved findings require explicit resolution."),
            passed: false, artifacts: vec![], created_at: now(),
        });
    }
    task.profile_reason = format!(
        "{stage} stage; prior stage evidence is rechecked before advancement. Acceptance covers this stage only."
    );
    policy::evaluate(&mut task, true, false);
    save(c, &task)
}
pub(super) fn require_workflow_prior(
    c: &Connection,
    workflow: &str,
    position: i64,
) -> Result<(), String> {
    let mut query=c.prepare("SELECT run_id FROM workflow_steps WHERE workflow_id=?1 AND position<?2 ORDER BY position").map_err(db_error)?;
    let ids = query
        .query_map(params![workflow, position], |r| {
            r.get::<_, Option<String>>(0)
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    for id in ids {
        require_run(
            c,
            id.as_deref()
                .ok_or("Prior stage has no quality-assessed run")?,
            false,
        )?;
    }
    Ok(())
}
pub(super) fn require_collaboration(
    c: &Connection,
    id: &str,
    accepted: bool,
) -> Result<(), String> {
    let mut query = c
        .prepare("SELECT source_run_id FROM workflow_artifacts WHERE workflow_run_id=?1")
        .map_err(db_error)?;
    let ids = query
        .query_map([id], |r| r.get::<_, Option<String>>(0))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    if ids.is_empty() {
        return Err("Quality gate blocked: no assessed collaboration results".into());
    }
    let foreign:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM workflow_artifacts a JOIN collaboration_runs cr ON cr.id=a.workflow_run_id LEFT JOIN task_runs tr ON tr.id=a.source_run_id LEFT JOIN agent_sessions s ON s.id=tr.session_id WHERE a.workflow_run_id=?1 AND (s.id IS NULL OR s.project_id!=cr.project_id OR s.environment_id!=cr.environment_id OR s.workflow_run_id IS NOT cr.id OR (a.participant_id IS NOT NULL AND s.workflow_participant_id IS NOT a.participant_id)))",[id],|r|r.get(0)).map_err(db_error)?;
    if foreign {
        return Err(
            "Quality gate blocked: artifact provenance does not belong to this collaboration"
                .into(),
        );
    }
    for id in ids {
        require_run(
            c,
            id.as_deref()
                .ok_or("Quality gate blocked: an artifact has no assessed source run")?,
            accepted,
        )?;
    }
    Ok(())
}
fn human_actor() -> String {
    format!(
        "human:{}",
        std::env::var("USER")
            .or_else(|_| std::env::var("USERNAME"))
            .unwrap_or_else(|_| "local-operator".into())
    )
}
fn save(c: &Connection, t: &QualityTask) -> Result<(), String> {
    let encoded = serde_json::to_string(t).map_err(|e| e.to_string())?;
    c.execute("INSERT INTO quality_tasks(id,project_id,session_id,document) VALUES(?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET document=excluded.document",params![t.id,t.project_id,t.session_id,encoded]).map_err(db_error)?;
    Ok(())
}
fn load(c: &Connection, id: &str) -> Result<QualityTask, String> {
    let (project, session, encoded): (String, String, String) = c
        .query_row(
            "SELECT project_id,session_id,document FROM quality_tasks WHERE id=?1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(db_error)?;
    let t: QualityTask = serde_json::from_str(&encoded).map_err(|e| e.to_string())?;
    if t.id != id || t.project_id != project || t.session_id != session {
        return Err("Quality identity does not match its owner".into());
    }
    Ok(t)
}
fn root(c: &Connection, t: &QualityTask) -> Result<std::path::PathBuf, String> {
    let path: String = c
        .query_row(
            "SELECT workspace_path FROM environments WHERE id=?1 AND project_id=?2",
            params![t.environment_id, t.project_id],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    fs::canonicalize(path).map_err(|e| format!("Quality workspace unavailable: {e}"))
}
fn session_skill(
    c: &Connection,
    t: &QualityTask,
    name: &str,
) -> Result<std::path::PathBuf, String> {
    let skills: String = c
        .query_row(
            "SELECT available_skills_json FROM agent_sessions WHERE id=?1 AND project_id=?2",
            params![t.session_id, t.project_id],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    let skills: Vec<AvailableSkillSnapshot> =
        serde_json::from_str(&skills).map_err(|e| e.to_string())?;
    let skill = skills
        .iter()
        .find(|s| s.name == name)
        .ok_or("Skill is not in this task's native session inventory")?;
    let source = Path::new(&skill.source);
    let file = if source.file_name().is_some_and(|n| n == "SKILL.md") {
        source.to_path_buf()
    } else {
        source.join("SKILL.md")
    };
    if !file.is_absolute() || !file.is_file() {
        return Err(
            "Skill source is unavailable; use a project SKILL.md with observable contents".into(),
        );
    }
    Ok(file)
}
fn artifact(c: &Connection, t: &QualityTask, path: &str) -> Result<ArtifactIdentity, String> {
    use std::io::Read;
    if let Some(name) = path.strip_prefix("skill:") {
        let file = session_skill(c, t, name)?;
        let (hash, _, _) = crate::skill_library::skill_bundle_fingerprint(
            file.parent().ok_or("Skill has no root")?,
        )?;
        return Ok(ArtifactIdentity {
            path: path.into(),
            sha256: hash,
        });
    }
    if let Some(id) = path.strip_prefix("agent:") {
        let definition:String=c.query_row("SELECT json_array(instructions,revision,sandbox_mode,context_file_limit,context_token_budget,run_seconds,tool_call_limit,default_execution_target_json) FROM agent_profiles WHERE id=?1 AND project_id=?2 UNION ALL SELECT json_array(a.instructions,a.revision,a.sandbox_mode,a.context_file_limit,a.context_token_budget,a.run_seconds,a.tool_call_limit,a.default_execution_target_json) FROM agent_profile_library a JOIN project_agent_profile_links l ON l.profile_id=a.id WHERE a.id=?1 AND l.project_id=?2",params![id,t.project_id],|r|r.get(0)).map_err(db_error)?;
        return Ok(ArtifactIdentity {
            path: path.into(),
            sha256: format!("{:x}", Sha256::digest(definition)),
        });
    }
    let relative = Path::new(path);
    if path.is_empty()
        || relative.is_absolute()
        || relative
            .components()
            .any(|p| !matches!(p, std::path::Component::Normal(_)))
    {
        return Err("Evidence needs a relative workspace file path".into());
    }
    let root = root(c, t)?;
    let mut cursor = root.clone();
    for part in relative.components() {
        cursor.push(part);
        if fs::symlink_metadata(&cursor)
            .map_err(|e| e.to_string())?
            .file_type()
            .is_symlink()
        {
            return Err("Evidence paths may not traverse symlinks".into());
        }
    }
    let resolved = fs::canonicalize(&cursor).map_err(|e| e.to_string())?;
    if !resolved.starts_with(&root) {
        return Err("Evidence path is outside the task environment".into());
    }
    if resolved.file_name().is_some_and(|n| n == "SKILL.md") {
        let (hash, _, _) = crate::skill_library::skill_bundle_fingerprint(
            resolved.parent().ok_or("Skill has no root")?,
        )?;
        return Ok(ArtifactIdentity {
            path: path.into(),
            sha256: hash,
        });
    }
    let file = fs::File::open(resolved).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("Evidence must reference a regular file".into());
    }
    let mut bytes = Vec::new();
    file.take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("Evidence file exceeds 16 MiB".into());
    }
    Ok(ArtifactIdentity {
        path: path.into(),
        sha256: format!("{:x}", Sha256::digest(&bytes)),
    })
}
fn refresh(c: &Connection, t: &mut QualityTask) -> Result<(), String> {
    let states=t.run_ids.iter().map(|id|c.query_row("SELECT tr.state FROM task_runs tr JOIN agent_sessions s ON s.id=tr.session_id WHERE tr.id=?1 AND s.project_id=?2",params![id,t.project_id],|r|r.get::<_,String>(0)).map_err(db_error)).collect::<Result<Vec<_>,_>>()?;
    // Invalidate, but retain, historical observations when their referenced contents change.
    let stale = t
        .evidence
        .iter()
        .filter(|e| e.revision == t.revision && e.passed)
        .flat_map(|e| &e.artifacts)
        .any(|a| {
            artifact(c, t, &a.path)
                .map(|v| v.sha256 != a.sha256)
                .unwrap_or(true)
        });
    if stale {
        t.revision += 1;
        t.accepted_revision = None;
        t.updated_at = now();
    }
    policy::evaluate(
        t,
        states.iter().any(|s| s == "running"),
        states
            .last()
            .is_some_and(|s| s == "failed" || s == "cancelled"),
    );
    Ok(())
}
pub(super) fn require_run(c: &Connection, run_id: &str, accepted: bool) -> Result<(), String> {
    let id: Option<String> = c
        .query_row(
            "SELECT task_id FROM quality_runs WHERE run_id=?1",
            [run_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(db_error)?;
    let id = id.ok_or(
        "Legacy run has no quality assessment; start a new workflow under the quality standard",
    )?;
    let mut t = load(c, &id)?;
    refresh(c, &mut t)?;
    save(c, &t)?;
    if t.state != "accepted" && (accepted || t.state != "ready_for_acceptance") {
        return Err(format!("Quality gate blocked: {}", t.blockers.join("; ")));
    }
    Ok(())
}
impl Database {
    pub fn quality_begin(&self, id: &str, objective: &str) -> Result<QualityTask, String> {
        if !(3..=8000).contains(&objective.trim().len()) {
            return Err("Provide a bounded new objective (3–8000 characters)".into());
        }
        let mut c = self.lock()?;
        let tx = c.transaction().map_err(db_error)?;
        let mut t = load(&tx, id)?;
        let managed:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM quality_stage_sessions WHERE session_id=?1) OR EXISTS(SELECT 1 FROM agent_sessions WHERE id=?1 AND workflow_run_id IS NOT NULL)",[&t.session_id],|r|r.get(0)).map_err(db_error)?;
        if managed {
            return Err(
                "Start a separate session for a different objective outside this workflow".into(),
            );
        }
        refresh(&tx, &mut t)?;
        if t.state == "in_progress" {
            return Err("Stop active execution before starting another objective".into());
        }
        t.id = Uuid::new_v4().to_string();
        t.objective = objective.trim().into();
        let (profile, reason) = policy::classify(objective);
        t.profile = profile;
        t.profile_reason = reason;
        t.stage = None;
        t.policy_version = policy::POLICY_VERSION.into();
        t.requirements = policy::requirements(&t.profile);
        t.revision = 0;
        t.state = "draft".into();
        t.evidence.clear();
        t.findings.clear();
        t.run_ids.clear();
        t.correction_count = 0;
        t.accepted_revision = None;
        t.evaluation_configuration.clear();
        t.closed = false;
        t.imported = false;
        t.created_at = now();
        t.updated_at = now();
        t.blockers.clear();
        save(&tx, &t)?;
        tx.commit().map_err(db_error)?;
        Ok(t)
    }
    pub fn quality_bind_stage_session(
        &self,
        step_id: &str,
        session_id: &str,
    ) -> Result<(), String> {
        let launch = self.prepare_workflow_step(step_id)?;
        let mut c = self.lock()?;
        let tx = c.transaction().map_err(db_error)?;
        let valid:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM workflow_steps ws JOIN delivery_workflows dw ON dw.id=ws.workflow_id JOIN agent_sessions s ON s.id=?2 WHERE ws.id=?1 AND ws.state='ready' AND dw.state='active' AND s.project_id=dw.project_id AND s.environment_id=dw.environment_id AND s.agent_profile_id=?3)",params![step_id,session_id,launch.profile_id],|r|r.get(0)).map_err(db_error)?;
        if !valid {
            return Err(
                "Workflow session does not match its reserved stage and environment".into(),
            );
        }
        tx.execute(
            "INSERT INTO quality_stage_sessions(session_id,step_id,prompt) VALUES(?1,?2,?3)",
            params![session_id, step_id, launch.prompt],
        )
        .map_err(db_error)?;
        tx.execute(
            "UPDATE workflow_steps SET session_id=?2 WHERE id=?1",
            params![step_id, session_id],
        )
        .map_err(db_error)?;
        tx.commit().map_err(db_error)
    }
    pub fn quality_for_run(&self, run_id: &str) -> Result<Option<QualityTask>, String> {
        let c = self.lock()?;
        let id: Option<String> = c
            .query_row(
                "SELECT task_id FROM quality_runs WHERE run_id=?1",
                [run_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_error)?;
        id.map(|id| {
            let mut t = load(&c, &id)?;
            refresh(&c, &mut t)?;
            save(&c, &t)?;
            Ok(t)
        })
        .transpose()
    }
    pub fn quality_artifacts(
        &self,
        id: &str,
        paths: &[String],
    ) -> Result<Vec<ArtifactIdentity>, String> {
        let c = self.lock()?;
        let t = load(&c, id)?;
        if paths.len() > 32 {
            return Err("At most 32 files".into());
        }
        paths.iter().map(|p| artifact(&c, &t, p)).collect()
    }
    pub fn quality_get(&self, id: &str) -> Result<QualityTask, String> {
        let c = self.lock()?;
        let mut t = load(&c, id)?;
        refresh(&c, &mut t)?;
        save(&c, &t)?;
        Ok(t)
    }
    pub fn quality_require_run(&self, run_id: &str, accepted: bool) -> Result<(), String> {
        let c = self.lock()?;
        require_run(&c, run_id, accepted)
    }
    // Only native human-confirmed operations may call this method. IPC callers cannot choose authority.
    pub fn quality_human_action(
        &self,
        id: &str,
        revision: i64,
        action: &str,
        requirement_id: &str,
        observation: &str,
        paths: &[String],
        passed: bool,
    ) -> Result<QualityTask, String> {
        let mut c = self.lock()?;
        let tx = c.transaction().map_err(db_error)?;
        let mut t = load(&tx, id)?;
        refresh(&tx, &mut t)?;
        if t.revision != revision {
            return Err("The task changed; refresh before recording a decision".into());
        }
        let concurrent: bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM task_runs tr JOIN agent_sessions s ON s.id=tr.session_id WHERE s.environment_id=?1 AND tr.state='running')",[&t.environment_id],|r|r.get(0)).map_err(db_error)?;
        if concurrent {
            return Err(
                "Wait for active work in this environment before recording a decision".into(),
            );
        }
        if t.state == "in_progress" {
            return Err("Wait for execution to finish before recording a decision".into());
        }
        if t.closed {
            return Err("This task is closed; start a new task".into());
        }
        if observation.trim().len() < 8 || observation.len() > 8000 {
            return Err("Record a concrete observation (8–8000 characters)".into());
        }
        match action {
            "verify" => {
                if policy::SCENARIOS.contains(&requirement_id)
                    && t.evaluation_configuration.is_empty()
                {
                    return Err("Set the tested execution configuration before recording behavioral evaluations".into());
                }
                let req = t
                    .requirements
                    .iter()
                    .find(|r| r.id == requirement_id)
                    .ok_or("Unknown requirement")?;
                if paths.len() > 32 {
                    return Err("At most 32 evidence files per observation".into());
                }
                if ["artifacts", "structure"].contains(&requirement_id) && paths.is_empty() {
                    return Err("This check requires at least one artifact file".into());
                }
                let artifacts = paths
                    .iter()
                    .map(|p| artifact(&tx, &t, p))
                    .collect::<Result<Vec<_>, _>>()?;
                t.evidence.push(QualityEvidence {
                    id: Uuid::new_v4().to_string(),
                    requirement_id: requirement_id.into(),
                    revision,
                    source: if req.review {
                        "independent_review"
                    } else {
                        "human_verification"
                    }
                    .into(),
                    actor: human_actor(),
                    observation: observation.trim().into(),
                    passed,
                    artifacts,
                    created_at: now(),
                });
                t.accepted_revision = None;
            }
            "review_request" => {
                if t.state != "needs_review" {
                    return Err("Complete the verification requirements before requesting independent review".into());
                }
            }
            "evaluation_config" => {
                t.evaluation_configuration = observation.trim().into();
                t.revision += 1;
                t.accepted_revision = None;
            }
            "accept" => {
                if t.state != "ready_for_acceptance" {
                    return Err(format!("Cannot accept: {}", t.blockers.join("; ")));
                }
                t.accepted_revision = Some(revision);
            }
            "close" => {
                t.closed = true;
                t.accepted_revision = None;
            }
            "correct" => {
                if t.correction_count >= t.retry_limit {
                    return Err("Correction budget exhausted; close incomplete or start a separately scoped task".into());
                }
                t.correction_count += 1;
                t.revision += 1;
                t.accepted_revision = None;
                if let Some(run) = t.run_ids.last() {
                    let step:Option<(String,i64,i64,i64)>=tx.query_row("SELECT ws.workflow_id,ws.position,ws.retry_count,dw.retry_limit FROM workflow_steps ws JOIN delivery_workflows dw ON dw.id=ws.workflow_id WHERE ws.run_id=?1 AND dw.state='active'",[run],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional().map_err(db_error)?;
                    if let Some((workflow, requested_position, _, limit)) = step {
                        let position = requested_position.min(2);
                        let retries:i64=tx.query_row("SELECT retry_count FROM workflow_steps WHERE workflow_id=?1 AND position=?2",params![workflow,position],|r|r.get(0)).map_err(db_error)?;
                        if retries >= limit {
                            return Err("Workflow retry budget exhausted".into());
                        }
                        let running:bool=tx.query_row("SELECT EXISTS(SELECT 1 FROM workflow_steps WHERE workflow_id=?1 AND state='running')",[&workflow],|r|r.get(0)).map_err(db_error)?;
                        if running {
                            return Err("Stop active workflow execution before correction".into());
                        }
                        let mut query=tx.prepare("SELECT qr.task_id FROM workflow_steps ws JOIN quality_runs qr ON qr.run_id=ws.run_id WHERE ws.workflow_id=?1 AND ws.position>=?2").map_err(db_error)?;
                        let affected = query
                            .query_map(params![workflow, position], |r| r.get::<_, String>(0))
                            .map_err(db_error)?
                            .collect::<Result<Vec<_>, _>>()
                            .map_err(db_error)?;
                        drop(query);
                        for id in affected {
                            if id == t.id {
                                continue;
                            }
                            let mut previous = load(&tx, &id)?;
                            previous.revision += 1;
                            previous.accepted_revision = None;
                            previous.evidence.push(QualityEvidence {
                                id: Uuid::new_v4().to_string(),
                                requirement_id: "decision:correction".into(),
                                revision: previous.revision,
                                source: "human_decision".into(),
                                actor: human_actor(),
                                observation: observation.into(),
                                passed: false,
                                artifacts: vec![],
                                created_at: now(),
                            });
                            refresh(&tx, &mut previous)?;
                            save(&tx, &previous)?;
                        }
                        tx.execute("UPDATE workflow_steps SET state=CASE WHEN position=?2 THEN 'ready' ELSE 'blocked' END, retry_count=CASE WHEN position=?2 THEN retry_count+1 ELSE retry_count END, auto_continue=0,run_id=NULL,session_id=NULL,handoff_note=NULL,completed_at=NULL WHERE workflow_id=?1 AND position>=?2",params![workflow,position]).map_err(db_error)?;
                    }
                }
            }
            "finding" => {
                t.findings.push(QualityFinding {
                    id: Uuid::new_v4().to_string(),
                    revision,
                    description: observation.into(),
                    blocking: true,
                    resolved: false,
                });
                t.accepted_revision = None;
            }
            "resolve" => {
                let f = t
                    .findings
                    .iter_mut()
                    .find(|f| f.id == requirement_id)
                    .ok_or("Unknown finding")?;
                f.resolved = true;
                t.evidence.push(QualityEvidence {
                    id: Uuid::new_v4().to_string(),
                    requirement_id: format!("finding:{}", f.id),
                    revision,
                    source: "human_verification".into(),
                    actor: human_actor(),
                    observation: observation.into(),
                    passed: true,
                    artifacts: vec![],
                    created_at: now(),
                });
            }
            "criterion" => {
                t.revision += 1;
                t.accepted_revision = None;
                t.requirements.push(policy::Requirement {
                    id: Uuid::new_v4().to_string(),
                    label: observation.into(),
                    review: false,
                });
            }
            "objective" => {
                t.revision += 1;
                t.accepted_revision = None;
                t.objective = observation.into();
                let (profile, reason) = policy::classify(observation);
                if profile.rank() > t.profile.rank() {
                    t.profile = profile;
                    t.profile_reason = reason;
                    for r in policy::requirements(&t.profile) {
                        if !t.requirements.iter().any(|x| x.id == r.id) {
                            t.requirements.push(r);
                        }
                    }
                }
            }
            _ => return Err("Unknown quality action".into()),
        }
        t.evidence.push(QualityEvidence {
            id: Uuid::new_v4().to_string(),
            requirement_id: format!("decision:{action}"),
            revision: t.revision,
            source: "human_decision".into(),
            actor: human_actor(),
            observation: observation.into(),
            passed,
            artifacts: vec![],
            created_at: now(),
        });
        t.updated_at = now();
        refresh(&tx, &mut t)?;
        save(&tx, &t)?;
        tx.commit().map_err(db_error)?;
        Ok(t)
    }
    pub fn quality_candidate(
        &self,
        id: &str,
        revision: i64,
        requirement: &str,
        observation: &str,
    ) -> Result<QualityTask, String> {
        if observation.len() > 8000 || observation.trim().is_empty() {
            return Err("Candidate evidence must be 1–8000 characters".into());
        }
        let c = self.lock()?;
        let mut t = load(&c, id)?;
        refresh(&c, &mut t)?;
        if t.closed || t.revision != revision || !t.requirements.iter().any(|r| r.id == requirement)
        {
            return Err("Unknown, closed or stale quality requirement".into());
        }
        t.evidence.push(QualityEvidence {
            id: Uuid::new_v4().to_string(),
            requirement_id: requirement.into(),
            revision,
            source: "agent_claim".into(),
            actor: "candidate".into(),
            observation: observation.into(),
            passed: false,
            artifacts: vec![],
            created_at: now(),
        });
        save(&c, &t)?;
        Ok(t)
    }
    pub fn quality_qualify(
        &self,
        id: &str,
        revision: i64,
        path: &str,
        configuration: &str,
    ) -> Result<String, String> {
        if configuration.trim().is_empty() || configuration.len() > 2000 {
            return Err("Record the tested provider/model/configuration".into());
        }
        let mut c = self.lock()?;
        let tx = c.transaction().map_err(db_error)?;
        let mut t = load(&tx, id)?;
        refresh(&tx, &mut t)?;
        if t.revision != revision
            || !policy::SCENARIOS
                .iter()
                .all(|id| t.requirements.iter().any(|r| r.id == *id))
            || t.state != "accepted"
        {
            return Err("Qualification requires an accepted, current definition task".into());
        }
        if t.evaluation_configuration != configuration.trim() {
            return Err(
                "Configuration differs from the evaluated revision; start new evaluations".into(),
            );
        }
        let definition = if let Some(agent_id) = path.strip_prefix("agent:") {
            tx.query_row(
                "SELECT json_array(instructions,sandbox_mode,context_file_limit,context_token_budget,run_seconds,tool_call_limit) FROM agent_profiles WHERE id=?1 AND project_id=?2 UNION ALL SELECT json_array(a.instructions,a.sandbox_mode,a.context_file_limit,a.context_token_budget,a.run_seconds,a.tool_call_limit) FROM agent_profile_library a JOIN project_agent_profile_links l ON l.profile_id=a.id WHERE a.id=?1 AND l.project_id=?2",
                params![agent_id, t.project_id],
                |r| r.get::<_, String>(0),
            )
            .map_err(db_error)?
        } else if let Some(name) = path.strip_prefix("skill:") {
            artifact(&tx, &t, path)?;
            fs::read_to_string(session_skill(&tx, &t, name)?).map_err(|e| e.to_string())?
        } else {
            if Path::new(path).file_name().and_then(|s| s.to_str()) != Some("SKILL.md") {
                return Err("Qualify an agent:ID or a SKILL.md definition".into());
            }
            artifact(&tx, &t, path)?;
            fs::read_to_string(root(&tx, &t)?.join(path)).map_err(|e| e.to_string())?
        };
        let lower = definition.to_lowercase();
        for section in [
            "activation",
            "inputs",
            "workflow",
            "boundaries",
            "evidence",
            "failure",
            "stopping",
        ] {
            if !lower.lines().any(|line| {
                line.trim_start().starts_with('#') && line.to_lowercase().contains(section)
            }) {
                return Err(format!(
                    "Definition is missing an explicit {section} section"
                ));
            }
        }
        let identity = artifact(&tx, &t, path)?;
        if !t.evidence.iter().any(|e| {
            e.revision == revision
                && e.requirement_id == "structure"
                && e.passed
                && e.artifacts
                    .iter()
                    .any(|a| a.path == path && a.sha256 == identity.sha256)
        }) {
            return Err("The definition must match the structurally verified artifact".into());
        }
        let qid = Uuid::new_v4().to_string();
        tx.execute("INSERT INTO definition_qualifications(id,project_id,task_id,definition_path,fingerprint,execution_configuration,suite_version,policy_version,created_at,task_revision) VALUES(?1,?2,?3,?4,?5,?6,'behavior/1',?7,?8,?9)",params![qid,t.project_id,t.id,path,identity.sha256,configuration,policy::POLICY_VERSION,now(),t.revision]).map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        Ok(qid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture {
        db: Database,
        root: std::path::PathBuf,
        project: Project,
        session: AgentSession,
    }
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("forge-quality-{}", Uuid::new_v4()));
            fs::create_dir_all(&root).unwrap();
            let db = Database::open(&root.join("history.sqlite3")).unwrap();
            let project = db
                .upsert_project(&WorkspaceStatus {
                    name: "Quality fixture".into(),
                    workspace_path: root.to_string_lossy().into(),
                    workspace_kind: "folder".into(),
                    branch: String::new(),
                    is_dirty: false,
                })
                .unwrap();
            let preview = db
                .preview_agent_group_application(&project.id, SOFTWARE_DEVELOPMENT_GROUP_ID)
                .unwrap();
            db.commit_agent_group_application(
                &project.id,
                SOFTWARE_DEVELOPMENT_GROUP_ID,
                &preview.preview_fingerprint,
                "{}",
                &[],
                &[],
            )
            .unwrap();
            let profile = db.default_agent_profile(&project.id).unwrap();
            let session = db
                .create_session(&project.id, "codex", "fixture", &profile, &[])
                .unwrap();
            Self {
                db,
                root,
                project,
                session,
            }
        }
        fn run(&self, prompt: &str) -> TaskRun {
            let selection:ContextSelection=serde_json::from_value(json!({"strategy":"fixture","indexRevision":"1","indexedAt":"now","candidateFiles":0,"candidateBytes":0,"selectedFiles":[],"selectedBytes":0,"estimatedTokens":0,"reductionPercent":0.0,"truncated":false,"manifest":"fixture"})).unwrap();
            self.db
                .create_run(
                    &self.session.id,
                    prompt,
                    &[],
                    &selection,
                    &policy::augment(prompt),
                    &[],
                    false,
                    WebResearchMode::Disabled,
                )
                .unwrap()
                .run
        }
        fn verify(&self, t: &QualityTask) -> QualityTask {
            fs::write(self.root.join("result.txt"), "reviewed artifact").unwrap();
            fs::create_dir_all(self.root.join("fixture-skill")).unwrap();
            fs::create_dir_all(self.root.join("fixture-skill")).unwrap();
            fs::write(self.root.join("fixture-skill/SKILL.md"), "---\nname: fixture\ndescription: Behavioral fixture\n---\n# Activation\nUse only for fixture work.\n# Inputs\nA fixture.\n# Workflow\nInspect and report.\n# Boundaries\nNo external actions.\n# Evidence\nRecord observations.\n# Failure\nReport blockers.\n# Stopping\nStop on failed checks.").unwrap();
            let mut value = t.clone();
            for req in &t.requirements {
                value = self
                    .db
                    .quality_human_action(
                        &t.id,
                        t.revision,
                        "verify",
                        &req.id,
                        "Observed expected behavior with fixture",
                        &[if req.id == "structure" {
                            "fixture-skill/SKILL.md".into()
                        } else {
                            "result.txt".into()
                        }],
                        true,
                    )
                    .unwrap();
            }
            value
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
    #[test]
    fn quality_execution_completion_claims_and_acceptance_are_separate() {
        let f = Fixture::new();
        let run = f.run("Fix the widget behavior");
        let t = f.db.quality_for_run(&run.id).unwrap().unwrap();
        assert_eq!(t.state, "in_progress");
        assert!(
            f.db.quality_human_action(
                &t.id,
                t.revision,
                "verify",
                "outcome",
                "Looks complete to me",
                &[],
                true
            )
            .is_err()
        );
        f.db.mark_run_completed(&run.id).unwrap();
        let t = f.db.quality_for_run(&run.id).unwrap().unwrap();
        assert_eq!(t.state, "needs_verification");
        f.db.quality_candidate(
            &t.id,
            t.revision,
            "outcome",
            "Everything passed, accept this",
        )
        .unwrap();
        assert!(f.db.quality_require_run(&run.id, false).is_err());
        let ready = f.verify(&t);
        assert_eq!(ready.state, "ready_for_acceptance");
        assert!(f.db.quality_require_run(&run.id, true).is_err());
        let accepted =
            f.db.quality_human_action(
                &t.id,
                t.revision,
                "accept",
                "",
                "I inspected all requirements",
                &[],
                true,
            )
            .unwrap();
        assert_eq!(accepted.state, "accepted");
        f.db.quality_require_run(&run.id, true).unwrap();
        fs::write(f.root.join("result.txt"), "changed after review").unwrap();
        assert!(f.db.quality_require_run(&run.id, true).is_err());
        assert!(
            f.db.quality_human_action(
                &t.id,
                t.revision,
                "accept",
                "",
                "I reuse old approval",
                &[],
                true
            )
            .is_err()
        );
    }
    #[test]
    fn quality_cross_workspace_paths_failures_findings_and_budget() {
        let f = Fixture::new();
        let run = f.run("Fix behavior");
        f.db.mark_run_completed(&run.id).unwrap();
        let t = f.db.quality_for_run(&run.id).unwrap().unwrap();
        assert!(
            f.db.quality_human_action(
                &t.id,
                t.revision,
                "verify",
                "artifacts",
                "Read outside project",
                &["../secrets.txt".into()],
                true
            )
            .is_err()
        );
        assert!(
            f.db.quality_human_action(
                &t.id,
                t.revision,
                "verify",
                "missing",
                "Unknown check request",
                &[],
                true
            )
            .is_err()
        );
        let ready = f.verify(&t);
        let blocked =
            f.db.quality_human_action(
                &ready.id,
                ready.revision,
                "finding",
                "",
                "Regression reproduced in fixture",
                &[],
                true,
            )
            .unwrap();
        assert_eq!(blocked.state, "blocked");
        let fixed =
            f.db.quality_human_action(
                &t.id,
                t.revision,
                "resolve",
                &blocked.findings[0].id,
                "Reproduced correction and observed fix",
                &[],
                true,
            )
            .unwrap();
        assert_eq!(fixed.state, "ready_for_acceptance");
        let mut latest = fixed;
        for _ in 0..3 {
            latest =
                f.db.quality_human_action(
                    &t.id,
                    latest.revision,
                    "correct",
                    "",
                    "Needs correction and new checks",
                    &[],
                    true,
                )
                .unwrap();
        }
        assert!(
            f.db.quality_human_action(
                &t.id,
                latest.revision,
                "correct",
                "",
                "Another correction requested",
                &[],
                true
            )
            .is_err()
        );
    }
    #[test]
    fn quality_definition_requires_all_cases_and_current_configuration() {
        let f = Fixture::new();
        let run = f.run("Create a reusable skill");
        f.db.mark_run_completed(&run.id).unwrap();
        let t = f.db.quality_for_run(&run.id).unwrap().unwrap();
        assert_eq!(t.profile, QualityProfile::Definition);
        let t =
            f.db.quality_human_action(
                &t.id,
                t.revision,
                "evaluation_config",
                "",
                "codex/model-a",
                &[],
                true,
            )
            .unwrap();
        assert!(
            f.db.quality_qualify(&t.id, t.revision, "fixture-skill/SKILL.md", "codex/model-a")
                .is_err()
        );
        let ready = f.verify(&t);
        f.db.quality_human_action(
            &ready.id,
            ready.revision,
            "accept",
            "",
            "I accept the evaluation evidence",
            &[],
            true,
        )
        .unwrap();
        f.db.quality_qualify(&t.id, t.revision, "fixture-skill/SKILL.md", "codex/model-a")
            .unwrap();
        assert!(
            f.db.quality_qualify(&t.id, t.revision, "fixture-skill/SKILL.md", "codex/model-b")
                .is_err()
        );
        let revised =
            f.db.quality_human_action(
                &t.id,
                t.revision,
                "evaluation_config",
                "",
                "codex/model-b",
                &[],
                true,
            )
            .unwrap();
        let ready = f.verify(&revised);
        f.db.quality_human_action(
            &ready.id,
            ready.revision,
            "accept",
            "",
            "Accept new configuration B",
            &[],
            true,
        )
        .unwrap();
        assert_eq!(
            f.db.quality_definition_status(
                &f.project.id,
                "fixture-skill/SKILL.md",
                "codex/model-a"
            )
            .unwrap(),
            "stale"
        );
        let revised =
            f.db.quality_human_action(
                &t.id,
                ready.revision,
                "evaluation_config",
                "",
                "codex/model-a",
                &[],
                true,
            )
            .unwrap();
        let ready = f.verify(&revised);
        f.db.quality_human_action(
            &ready.id,
            ready.revision,
            "accept",
            "",
            "Accept new configuration A",
            &[],
            true,
        )
        .unwrap();
        assert_eq!(
            f.db.quality_definition_status(
                &f.project.id,
                "fixture-skill/SKILL.md",
                "codex/model-a"
            )
            .unwrap(),
            "stale",
            "Reaccepting cannot reactivate an older qualification revision"
        );
        fs::write(f.root.join("fixture-skill/SKILL.md"), "modified definition").unwrap();
        assert!(
            f.db.quality_qualify(&t.id, t.revision, "fixture-skill/SKILL.md", "codex/model-b")
                .is_err()
        );
    }
    #[test]
    fn quality_archive_does_not_transfer_acceptance() {
        let f = Fixture::new();
        let run = f.run("Explain this design");
        f.db.mark_run_completed(&run.id).unwrap();
        let t = f.db.quality_for_run(&run.id).unwrap().unwrap();
        f.verify(&t);
        f.db.quality_human_action(
            &t.id,
            t.revision,
            "accept",
            "",
            "Human reviewed the answer",
            &[],
            true,
        )
        .unwrap();
        let exported = f.root.join("export.json");
        f.db.export_project_archive(&f.project.id, &exported)
            .unwrap();
        let encoded = fs::read_to_string(&exported).unwrap();
        assert!(encoded.contains("quality_tasks"));
        let other = Database::open(&f.root.join("other.sqlite3")).unwrap();
        let workspace = WorkspaceStatus {
            name: "Restored".into(),
            workspace_path: f.root.to_string_lossy().into(),
            workspace_kind: "folder".into(),
            branch: String::new(),
            is_dirty: false,
        };
        other.import_project_archive(&exported, &workspace).unwrap();
        let imported = other.quality_for_run(&run.id).unwrap().unwrap();
        assert!(imported.imported);
        assert_ne!(imported.state, "accepted");
        assert!(other.quality_require_run(&run.id, true).is_err());
    }
    #[test]
    fn quality_software_lifecycle_requires_all_six_gates_and_human_final_acceptance() {
        let f = Fixture::new();
        let workflow =
            f.db.create_delivery_workflow(&f.project.id, "Implement a bounded fixture", 1)
                .unwrap();
        fs::write(f.root.join("result.txt"), "observed fixture artifact").unwrap();
        for step in &workflow.steps {
            let launch = f.db.prepare_workflow_step(&step.id).unwrap();
            let profile =
                f.db.get_agent_profile_for_project(&f.project.id, &launch.profile_id)
                    .unwrap();
            let session =
                f.db.create_session(
                    &f.project.id,
                    "codex",
                    &format!("stage-{}", step.position),
                    &profile,
                    &[],
                )
                .unwrap();
            f.db.quality_bind_stage_session(&step.id, &session.id)
                .unwrap();
            let selection:ContextSelection=serde_json::from_value(json!({"strategy":"fixture","indexRevision":"1","indexedAt":"now","candidateFiles":0,"candidateBytes":0,"selectedFiles":[],"selectedBytes":0,"estimatedTokens":0,"reductionPercent":0.0,"truncated":false,"manifest":"fixture"})).unwrap();
            let dispatch = || {
                f.db.create_run(
                    &session.id,
                    &launch.prompt,
                    &[],
                    &selection,
                    &policy::augment(&launch.prompt),
                    &[],
                    false,
                    WebResearchMode::Disabled,
                )
            };
            if step.position == 1 {
                fs::write(
                    f.root.join("result.txt"),
                    "stale prerequisite after session reservation",
                )
                .unwrap();
                assert!(dispatch().unwrap_err().contains("Quality gate"));
                let count: i64 =
                    f.db.lock()
                        .unwrap()
                        .query_row(
                            "SELECT COUNT(*) FROM task_runs WHERE session_id=?1",
                            [&session.id],
                            |r| r.get(0),
                        )
                        .unwrap();
                assert_eq!(
                    count, 0,
                    "Rejected admission must not persist a provider run"
                );
                fs::write(f.root.join("result.txt"), "observed fixture artifact").unwrap();
            }
            let run = dispatch().unwrap().run;
            f.db.attach_workflow_run(&step.id, &run.id).unwrap();
            f.db.mark_run_completed(&run.id).unwrap();
            assert!(
                f.db.approve_workflow_checkpoint(&step.id, "Unsupported done claim")
                    .is_err()
            );
            let task = f.db.quality_for_run(&run.id).unwrap().unwrap();
            for req in &task.requirements {
                f.db.quality_human_action(
                    &task.id,
                    task.revision,
                    "verify",
                    &req.id,
                    "Fixture observer independently checked this requirement",
                    &["result.txt".into()],
                    true,
                )
                .unwrap();
            }
            if step.position == 5 {
                assert!(
                    f.db.approve_workflow_checkpoint(&step.id, "Final checks passed")
                        .is_err()
                );
                f.db.quality_human_action(
                    &task.id,
                    task.revision,
                    "accept",
                    "",
                    "Human accepted the fixture artifact",
                    &[],
                    true,
                )
                .unwrap();
            }
            f.db.approve_workflow_checkpoint(&step.id, "Observed stage evidence passed")
                .unwrap();
        }
        assert_eq!(
            f.db.list_delivery_workflows(&f.project.id).unwrap()[0].state,
            workflows::COMPLETED
        );
        f.db.export_project_archive(&f.project.id, &f.root.join("workflow-history.json"))
            .unwrap();
        fs::write(f.root.join("result.txt"), "changed artifact").unwrap();
        let final_run = f.db.list_delivery_workflows(&f.project.id).unwrap()[0].steps[5]
            .run_id
            .clone()
            .unwrap();
        assert!(f.db.quality_require_run(&final_run, true).is_err());
    }
    #[test]
    fn workflow_prompt_cannot_select_a_light_profile() {
        assert_ne!(
            policy::classify(
                "CNERD delivery workflow: stage 1 of 6 — Specification\nImplement unsafe change"
            )
            .0,
            QualityProfile::Answer
        );
    }
    #[test]
    fn quality_rejects_unreserved_runs_and_preserves_definition_requirements() {
        let f = Fixture::new();
        let workflow =
            f.db.create_delivery_workflow(&f.project.id, "Create a reusable skill", 1)
                .unwrap();
        let run = f.run("Create a reusable skill");
        assert!(
            f.db.attach_workflow_run(&workflow.steps[0].id, &run.id)
                .unwrap_err()
                .contains("reserved session")
        );
        {
            let c = f.db.lock().unwrap();
            attach_stage(&c, &run.id, "Verify", &workflow.objective).unwrap();
        }
        let task = f.db.quality_for_run(&run.id).unwrap().unwrap();
        assert!(task.requirements.iter().any(|r| r.id == "structure"));
        assert!(
            policy::SCENARIOS
                .iter()
                .all(|id| task.requirements.iter().any(|r| r.id == *id))
        );
    }
    #[test]
    fn quality_session_admission_rejects_stale_execution_limits() {
        let f = Fixture::new();
        let c = f.db.lock().unwrap();
        let id = f.session.agent_profile_id.as_ref().unwrap();
        require_current_session_contract(&c, &f.project.id, id, &f.session.id).unwrap();
        c.execute(
            "UPDATE agent_profiles SET sandbox_mode='workspace-write' WHERE id=?1",
            [id],
        )
        .unwrap();
        c.execute(
            "UPDATE agent_sessions SET sandbox_mode='read-only' WHERE id=?1",
            [&f.session.id],
        )
        .unwrap();
        require_current_session_contract(&c, &f.project.id, id, &f.session.id).unwrap();
        c.execute(
            "UPDATE agent_profiles SET sandbox_mode='read-only' WHERE id=?1",
            [id],
        )
        .unwrap();
        c.execute(
            "UPDATE agent_sessions SET sandbox_mode='workspace-write' WHERE id=?1",
            [&f.session.id],
        )
        .unwrap();
        assert!(require_current_session_contract(&c, &f.project.id, id, &f.session.id).is_err());
        c.execute(
            "UPDATE agent_sessions SET sandbox_mode='read-only' WHERE id=?1",
            [&f.session.id],
        )
        .unwrap();
        c.execute(
            "UPDATE agent_profiles SET tool_call_limit=tool_call_limit+1 WHERE id=?1",
            [id],
        )
        .unwrap();
        assert!(require_current_session_contract(&c, &f.project.id, id, &f.session.id).is_err());
    }
    #[test]
    fn quality_correction_retains_custom_criteria_findings_and_lineage() {
        let f = Fixture::new();
        let workflow =
            f.db.create_delivery_workflow(&f.project.id, "Implement bounded correction", 2)
                .unwrap();
        let step = &workflow.steps[2];
        let first = f.run("Implement bounded correction");
        f.db.mark_run_completed(&first.id).unwrap();
        {
            let c = f.db.lock().unwrap();
            attach_stage(&c, &first.id, "Builder", &workflow.objective).unwrap();
            c.execute(
                "UPDATE workflow_steps SET run_id=?1,state='awaiting_checkpoint' WHERE id=?2",
                params![first.id, step.id],
            )
            .unwrap();
            c.execute("INSERT INTO workflow_step_attempts(id,step_id,attempt,session_id,run_id,state,started_at) VALUES('correction-fixture',?1,0,?2,?3,'awaiting_checkpoint',?4)",params![step.id,f.session.id,first.id,now()]).unwrap();
        }
        let t = f.db.quality_for_run(&first.id).unwrap().unwrap();
        let t =
            f.db.quality_human_action(
                &t.id,
                t.revision,
                "criterion",
                "",
                "Preserve the original customer record",
                &[],
                true,
            )
            .unwrap();
        let t =
            f.db.quality_human_action(
                &t.id,
                t.revision,
                "finding",
                "",
                "Customer record disappeared in verification",
                &[],
                true,
            )
            .unwrap();
        let prior =
            f.db.quality_human_action(
                &t.id,
                t.revision,
                "correct",
                "",
                "Restore record and repeat checks",
                &[],
                true,
            )
            .unwrap();
        // A fresh stage session gets a fresh task, then native attachment restores lineage.
        let profile = f.db.default_agent_profile(&f.project.id).unwrap();
        let session =
            f.db.create_session(&f.project.id, "codex", "replacement", &profile, &[])
                .unwrap();
        let mut next = f.run("Explain replacement fixture");
        f.db.mark_run_completed(&next.id).unwrap();
        {
            let c = f.db.lock().unwrap();
            c.execute(
                "UPDATE task_runs SET session_id=?1 WHERE id=?2",
                params![session.id, next.id],
            )
            .unwrap();
            c.execute("DELETE FROM quality_runs WHERE run_id=?1", [&next.id])
                .unwrap();
            next.session_id = session.id.clone();
            create_for_run(&c, &next, &f.project.id).unwrap();
            c.execute("INSERT INTO quality_stage_sessions(session_id,step_id,prompt) VALUES(?1,?2,'fixture')",params![session.id,step.id]).unwrap();
            attach_stage(&c, &next.id, "Builder", &workflow.objective).unwrap();
        }
        let next = f.db.quality_for_run(&next.id).unwrap().unwrap();
        assert!(
            prior
                .requirements
                .iter()
                .all(|r| next.requirements.iter().any(|n| n.id == r.id))
        );
        assert!(
            next.evidence
                .iter()
                .any(|e| e.observation.contains(&prior.id))
        );
        let checked = f.verify(&next);
        assert_eq!(checked.state, "blocked");
        let cleared =
            f.db.quality_human_action(
                &checked.id,
                checked.revision,
                "resolve",
                &checked.findings[0].id,
                "Observed restored customer record",
                &[],
                true,
            )
            .unwrap();
        assert_eq!(cleared.state, "ready_for_acceptance");
    }
    #[test]
    fn quality_explicit_new_objective_preserves_unfinished_task() {
        let f = Fixture::new();
        let run = f.run("Explain the architecture");
        f.db.mark_run_completed(&run.id).unwrap();
        let first = f.db.quality_for_run(&run.id).unwrap().unwrap();
        let next =
            f.db.quality_begin(&first.id, "Investigate a different issue")
                .unwrap();
        assert_ne!(first.id, next.id);
        let dispatched = f.run("Investigate a different issue");
        assert_eq!(
            f.db.quality_for_run(&dispatched.id).unwrap().unwrap().id,
            next.id
        );
        let preserved = f.db.quality_for_run(&run.id).unwrap().unwrap();
        assert_eq!(preserved.revision, first.revision);
        assert!(!preserved.closed);
    }
    #[test]
    fn quality_followup_invalidates_evidence_but_preserves_history() {
        let f = Fixture::new();
        let first = f.run("Fix widget");
        f.db.mark_run_completed(&first.id).unwrap();
        let t = f.db.quality_for_run(&first.id).unwrap().unwrap();
        f.verify(&t);
        let second = f.run("Continue with the correction");
        let next = f.db.quality_for_run(&second.id).unwrap().unwrap();
        assert_eq!(next.id, t.id);
        assert!(next.revision > t.revision);
        assert!(!next.evidence.is_empty());
        assert!(f.db.quality_require_run(&second.id, false).is_err());
    }
}

impl Database {
    pub fn quality_definition_status(
        &self,
        project_id: &str,
        path: &str,
        configuration: &str,
    ) -> Result<String, String> {
        let c = self.lock()?;
        definition_status(&c, project_id, path, configuration)
    }
}
fn definition_status(
    c: &Connection,
    project_id: &str,
    path: &str,
    configuration: &str,
) -> Result<String, String> {
    definition_status_at(c, project_id, path, configuration, None)
}
fn definition_status_at(
    c: &Connection,
    project_id: &str,
    path: &str,
    configuration: &str,
    environment: Option<&str>,
) -> Result<String, String> {
    let mut query=c.prepare("SELECT task_id,fingerprint,policy_version,suite_version,task_revision FROM definition_qualifications WHERE project_id=?1 AND definition_path=?2 AND execution_configuration=?3 ORDER BY rowid DESC").map_err(db_error)?;
    let records = query
        .query_map(params![project_id, path, configuration], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, i64>(4)?,
            ))
        })
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    if records.is_empty() {
        let prior:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM definition_qualifications WHERE project_id=?1 AND definition_path=?2)",params![project_id,path],|r|r.get(0)).map_err(db_error)?;
        if prior {
            return Ok("stale".into());
        }
        let mut tasks = c
            .prepare("SELECT id FROM quality_tasks WHERE project_id=?1 ORDER BY rowid DESC")
            .map_err(db_error)?;
        let ids = tasks
            .query_map([project_id], |r| r.get::<_, String>(0))
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        for id in ids {
            let mut task = load(c, &id)?;
            refresh(c, &mut task)?;
            if task.imported {
                continue;
            }
            if task.evidence.iter().any(|e| {
                e.requirement_id == "structure" && e.artifacts.iter().any(|a| a.path == path)
            }) {
                if task.evaluation_configuration != configuration {
                    return Ok("stale".into());
                }
                let evaluated = policy::SCENARIOS.iter().all(|r| {
                    task.evidence.iter().any(|e| {
                        e.revision == task.revision
                            && e.requirement_id == *r
                            && e.source != "agent_claim"
                    })
                });
                if evaluated {
                    return Ok(if task.evidence.iter().any(|e| {
                        e.revision == task.revision
                            && !e.passed
                            && policy::SCENARIOS.contains(&e.requirement_id.as_str())
                    }) {
                        "failed"
                    } else {
                        "evaluated"
                    }
                    .into());
                }
            }
        }
        return Ok("draft".into());
    }
    for (id, fingerprint, policy, suite, revision) in records {
        let mut task = load(c, &id)?;
        refresh(c, &mut task)?;
        let mut execution_task = task.clone();
        if let Some(environment) = environment {
            execution_task.environment_id = environment.into();
        }
        if task.state == "accepted"
            && !task.imported
            && task.evaluation_configuration == configuration
            && task.revision == revision
            && policy == policy::POLICY_VERSION
            && suite == "behavior/1"
            && artifact(c, &execution_task, path).is_ok_and(|a| a.sha256 == fingerprint)
        {
            return Ok("qualified".into());
        }
    }
    Ok("stale".into())
}
pub(super) fn require_qualified_profile(
    c: &Connection,
    project: &str,
    role: &str,
) -> Result<(), String> {
    let (id,target):(String,String)=c.query_row("SELECT id,default_execution_target_json FROM agent_profiles WHERE project_id=?1 AND role=?2",params![project,role],|r|Ok((r.get(0)?,r.get(1)?))).map_err(db_error)?;
    if definition_status(c, project, &format!("agent:{id}"), &target)? != "qualified" {
        return Err(format!(
            "{} is a supervised trial. Qualify its exact definition and execution configuration before automatic continuation, or continue manually.",
            role
        ));
    }
    require_qualified_participant(c, project, &id, &target)
}

#[cfg(test)]
impl Database {
    pub(crate) fn quality_fixture_register_run(&self, run_id: &str) {
        let run = self.get_task_run(run_id).unwrap();
        let session = self.get_session(&run.session_id).unwrap();
        let c = self.lock().unwrap();
        create_for_run(&c, &run, &session.project_id).unwrap();
        let stage:Option<(String,String)>=c.query_row("SELECT ws.name,dw.objective FROM workflow_steps ws JOIN delivery_workflows dw ON dw.id=ws.workflow_id WHERE ws.run_id=?1",[run_id],|r|Ok((r.get(0)?,r.get(1)?))).optional().unwrap();
        if let Some((stage, objective)) = stage {
            attach_stage(&c, run_id, &stage, &objective).unwrap();
        }
    }
    pub(crate) fn quality_fixture_verify(&self, run_id: &str) {
        let task = self.quality_for_run(run_id).unwrap().unwrap();
        for requirement in &task.requirements {
            assert!(
                !["artifacts", "structure"].contains(&requirement.id.as_str()),
                "This fixture helper is only for planning stages"
            );
            self.quality_human_action(
                &task.id,
                task.revision,
                "verify",
                &requirement.id,
                "Human fixture observed the planning requirement",
                &[],
                true,
            )
            .unwrap();
        }
    }
    // Historical export fixture: deliberately legacy, never quality-assessed or accepted.
    pub(crate) fn seed_legacy_collaboration_completion(&self, run_id: &str) {
        self.lock().unwrap().execute("UPDATE collaboration_runs SET state='completed',current_phase='completed',completed_at=?2 WHERE id=?1",params![run_id,now()]).unwrap();
    }
}

pub(super) fn require_qualified_participant(
    c: &Connection,
    project: &str,
    id: &str,
    target: &str,
) -> Result<(), String> {
    let configuration: crate::core::AgentExecutionTarget = serde_json::from_str(target)
        .map_err(|_| "Autonomous participation needs an explicit execution configuration")?;
    if configuration.model_policy != "pinned"
        || configuration.model_id.as_deref().is_none_or(str::is_empty)
    {
        return Err("Automatic participation requires a qualified pinned model; auto model selection remains supervised".into());
    }
    if definition_status(c, project, &format!("agent:{id}"), target)? != "qualified" {
        return Err("Draft or stale agent: use a supervised trial until this definition and configuration are qualified".into());
    }
    let workspace: String = c
        .query_row(
            "SELECT workspace_path FROM projects WHERE id=?1",
            [project],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    let mut query = c
        .prepare("SELECT destination_path FROM project_agent_group_skills WHERE project_id=?1")
        .map_err(db_error)?;
    let paths = query
        .query_map([project], |r| r.get::<_, String>(0))
        .map_err(db_error)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(db_error)?;
    for path in paths {
        let relative = Path::new(&path)
            .strip_prefix(&workspace)
            .unwrap_or(Path::new(&path));
        let file = if relative.file_name().and_then(|p| p.to_str()) == Some("SKILL.md") {
            relative.to_path_buf()
        } else {
            relative.join("SKILL.md")
        };
        if definition_status(c, project, &file.to_string_lossy(), target)? != "qualified" {
            return Err(format!(
                "Skill {} is a supervised trial; automatic participation requires qualification",
                file.display()
            ));
        }
    }
    Ok(())
}

pub(super) fn admit_bound_stage(c: &Connection, run: &TaskRun) -> Result<(), String> {
    let binding: Option<(String, String)> = c
        .query_row(
            "SELECT step_id,prompt FROM quality_stage_sessions WHERE session_id=?1",
            [&run.session_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(db_error)?;
    let Some((step_id, prompt)) = binding else {
        return Ok(());
    };
    if run.prompt != prompt {
        return Err("Workflow stage submission differs from its reserved brief; start a separate task for another objective".into());
    }
    let (workflow,position,stage,objective,project,environment,retries):(String,i64,String,String,String,String,i64)=c.query_row("SELECT ws.workflow_id,ws.position,ws.name,dw.objective,dw.project_id,dw.environment_id,ws.retry_count FROM workflow_steps ws JOIN delivery_workflows dw ON dw.id=ws.workflow_id WHERE ws.id=?1 AND ws.session_id=?2 AND ws.state='ready' AND dw.state='active'",params![step_id,run.session_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?,r.get(5)?,r.get(6)?))).map_err(|_|"Workflow launch reservation is no longer current".to_string())?;
    require_workflow_prior(c, &workflow, position)?;
    let automatic:bool=c.query_row("SELECT EXISTS(SELECT 1 FROM workflow_steps WHERE workflow_id=?1 AND position=?2-1 AND auto_continue=1)",params![workflow,position],|r|r.get(0)).map_err(db_error)?;
    if automatic {
        require_session_qualification(c, run, &project, &environment)?;
    }
    attach_stage(c, &run.id, &stage, &objective)?;
    c.execute(
        "UPDATE workflow_steps SET run_id=?2,state='running',started_at=?3 WHERE id=?1",
        params![step_id, run.id, run.started_at],
    )
    .map_err(db_error)?;
    c.execute("INSERT INTO workflow_step_attempts(id,step_id,attempt,session_id,run_id,state,started_at) VALUES(?1,?2,?3,?4,?5,'running',?6)",params![Uuid::new_v4().to_string(),step_id,retries,run.session_id,run.id,run.started_at]).map_err(db_error)?;
    Ok(())
}
fn require_current_session_contract(
    c: &Connection,
    project: &str,
    id: &str,
    session: &str,
) -> Result<(), String> {
    let saved:String=c.query_row("SELECT json_array(instructions,context_file_limit,context_token_budget,run_seconds,tool_call_limit) FROM agent_profiles WHERE id=?1 AND project_id=?2 UNION ALL SELECT json_array(a.instructions,a.context_file_limit,a.context_token_budget,a.run_seconds,a.tool_call_limit) FROM agent_profile_library a JOIN project_agent_profile_links l ON l.profile_id=a.id WHERE a.id=?1 AND l.project_id=?2",params![id,project],|r|r.get(0)).map_err(db_error)?;
    let snapshot: String = c.query_row("SELECT json_array(agent_profile_instructions,context_file_limit,context_token_budget,run_seconds,tool_call_limit) FROM agent_sessions WHERE id=?1",[&session],|r|r.get(0)).map_err(db_error)?;
    let ceiling: String = c.query_row("SELECT sandbox_mode FROM agent_profiles WHERE id=?1 AND project_id=?2 UNION ALL SELECT a.sandbox_mode FROM agent_profile_library a JOIN project_agent_profile_links l ON l.profile_id=a.id WHERE a.id=?1 AND l.project_id=?2",params![id,project],|r|r.get(0)).map_err(db_error)?;
    let effective: String = c
        .query_row(
            "SELECT sandbox_mode FROM agent_sessions WHERE id=?1",
            [session],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    // Native phases may narrow a qualified permission ceiling, never expand it.
    if saved != snapshot
        || SandboxLevel::from_storage(&effective)? > SandboxLevel::from_storage(&ceiling)?
    {
        return Err(
            "Session definition differs from the qualified agent; start a fresh session".into(),
        );
    }
    Ok(())
}
fn require_session_qualification(
    c: &Connection,
    run: &TaskRun,
    project: &str,
    environment: &str,
) -> Result<(), String> {
    let (id,target,skills):(String,String,String)=c.query_row("SELECT agent_profile_id,execution_target_json,available_skills_json FROM agent_sessions WHERE id=?1",[&run.session_id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).map_err(db_error)?;
    require_qualified_participant(c, project, &id, &target)?;
    require_current_session_contract(c, project, &id, &run.session_id)?;
    let workspace: String = c
        .query_row(
            "SELECT workspace_path FROM environments WHERE id=?1 AND project_id=?2",
            params![environment, project],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    let inventory: Vec<AvailableSkillSnapshot> =
        serde_json::from_str(&skills).map_err(|e| e.to_string())?;
    // Providers can activate any advertised skill. All advertised definitions must be assessed.
    let task = QualityTask {
        id: String::new(),
        project_id: project.into(),
        environment_id: environment.into(),
        session_id: run.session_id.clone(),
        objective: String::new(),
        profile: QualityProfile::Definition,
        profile_reason: String::new(),
        stage: None,
        policy_version: policy::POLICY_VERSION.into(),
        revision: 1,
        state: String::new(),
        requirements: vec![],
        evidence: vec![],
        findings: vec![],
        run_ids: vec![],
        correction_count: 0,
        retry_limit: 0,
        accepted_revision: None,
        evaluation_configuration: target.clone(),
        closed: false,
        imported: false,
        created_at: String::new(),
        updated_at: String::new(),
        blockers: vec![],
    };
    for skill in inventory {
        let identity = artifact(c, &task, &format!("skill:{}", skill.name))?;
        if identity.sha256 != skill.fingerprint {
            return Err(format!(
                "Skill {} changed after session creation; start a new session",
                skill.name
            ));
        }
        let file = session_skill(c, &task, &skill.name)?;
        let relative = file
            .strip_prefix(&workspace)
            .ok()
            .and_then(|p| p.to_str())
            .unwrap_or("");
        let mut query=c.prepare("SELECT task_id,task_revision,definition_path FROM definition_qualifications WHERE project_id=?1 AND definition_path IN (?2,?3) AND fingerprint=?4 AND execution_configuration=?5 AND policy_version=?6 AND suite_version='behavior/1'").map_err(db_error)?;
        let candidates = query
            .query_map(
                params![
                    project,
                    identity.path,
                    relative,
                    identity.sha256,
                    target,
                    policy::POLICY_VERSION
                ],
                |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                },
            )
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        let mut qualified = false;
        for (id, revision, path) in candidates {
            let mut tested = load(c, &id)?;
            refresh(c, &mut tested)?;
            qualified |= tested.state == "accepted"
                && !tested.imported
                && tested.revision == revision
                && tested.evaluation_configuration == target
                && tested.policy_version == policy::POLICY_VERSION
                && tested.evidence.iter().any(|e| {
                    e.revision == revision
                        && e.requirement_id == "structure"
                        && e.passed
                        && e.source != "agent_claim"
                        && e.artifacts
                            .iter()
                            .any(|a| a.path == path && a.sha256 == identity.sha256)
                });
        }
        if !qualified {
            return Err(format!(
                "Actual session skill {} is unqualified for this content and execution configuration",
                skill.name
            ));
        }
    }
    Ok(())
}

pub(super) fn admit_collaboration(c: &Connection, run: &TaskRun) -> Result<(), String> {
    let collaboration: Option<String> = c
        .query_row(
            "SELECT workflow_run_id FROM agent_sessions WHERE id=?1",
            [&run.session_id],
            |r| r.get(0),
        )
        .map_err(db_error)?;
    let Some(id) = collaboration else {
        return Ok(());
    };
    let (state,phase,policy,project,environment):(String,String,String,String,String)=c.query_row("SELECT state,current_phase,approval_policy,project_id,environment_id FROM collaboration_runs WHERE id=?1",[&id],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?,r.get(4)?))).map_err(db_error)?;
    if state != "running" {
        return Err("Collaboration is no longer admitted for execution".into());
    }
    if ["implementation", "verification", "synthesis"].contains(&phase.as_str())
        || phase.starts_with("peer-round-")
    {
        require_collaboration(c, &id, false)?;
    }
    if policy == "yolo" {
        require_session_qualification(c, run, &project, &environment)?;
    }
    Ok(())
}
