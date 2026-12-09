use super::*;
use crate::onboarding::Run;

pub(super) fn table_exists(connection: &Connection) -> Result<bool, String> {
    connection
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='client_onboarding_runs')",
            [],
            |row| row.get(0),
        )
        .map_err(db_error)
}

pub(super) fn delete_project_runs(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
) -> Result<(), String> {
    if table_exists(transaction)? {
        transaction
            .execute(
                "DELETE FROM client_onboarding_runs WHERE project_id=?1",
                [project_id],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

pub(super) fn initialize(connection: &Connection) -> Result<(), String> {
    connection.execute_batch("CREATE TABLE IF NOT EXISTS client_onboarding_runs (id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id), state TEXT NOT NULL, created_at TEXT NOT NULL, record_json TEXT NOT NULL); CREATE UNIQUE INDEX IF NOT EXISTS one_active_onboarding ON client_onboarding_runs(project_id) WHERE state='running';").map_err(db_error)
}

pub(super) fn validate_archive_row(row: &ArchiveRow, project_id: &str) -> Result<(), String> {
    let run: Run = serde_json::from_str(
        row.get("record_json")
            .and_then(Value::as_str)
            .ok_or("Missing onboarding record")?,
    )
    .map_err(|error| error.to_string())?;
    if run.project_id != project_id
        || row.get("id").and_then(Value::as_str) != Some(run.id.as_str())
        || row.get("state").and_then(Value::as_str) != Some(run.state.as_str())
        || row.get("created_at").and_then(Value::as_str) != Some(run.created_at.as_str())
    {
        return Err("Invalid onboarding record ownership or metadata.".into());
    }
    Ok(())
}

pub(super) fn make_inert(connection: &Connection, project_id: &str) -> Result<(), String> {
    if table_exists(connection)? {
        connection
            .execute(
                "UPDATE client_onboarding_runs SET state='interrupted',
                 record_json=json_set(record_json, '$.state', 'interrupted', '$.error', ?2)
             WHERE project_id=?1 AND state='running'",
                params![
                    project_id,
                    "Imported historical onboarding run. Start a new run to retry."
                ],
            )
            .map_err(db_error)?;
    }
    Ok(())
}

impl Database {
    pub fn initialize_onboarding(&self) -> Result<(), String> {
        initialize(&*self.lock()?)
    }
    pub fn save_onboarding(&self, run: &Run, insert: bool) -> Result<(), String> {
        let c = self.lock()?;
        let json = serde_json::to_string(run).map_err(|e| e.to_string())?;
        if insert {
            c.execute("INSERT INTO client_onboarding_runs(id,project_id,state,created_at,record_json) VALUES(?1,?2,?3,?4,?5)",params![run.id,run.project_id,run.state,run.created_at,json]).map_err(|e|format!("Could not reserve onboarding; a run may already be active: {e}"))?;
        } else {
            let n = c
                .execute(
                    "UPDATE client_onboarding_runs SET state=?2,record_json=?3 WHERE id=?1",
                    params![run.id, run.state, json],
                )
                .map_err(db_error)?;
            if n != 1 {
                return Err("Onboarding run disappeared.".into());
            }
        }
        Ok(())
    }
    pub fn latest_onboarding(&self, project: &str) -> Result<Option<Run>, String> {
        let c = self.lock()?;
        let json:Option<String>=c.query_row("SELECT record_json FROM client_onboarding_runs WHERE project_id=?1 ORDER BY created_at DESC LIMIT 1",[project],|r|r.get(0)).optional().map_err(db_error)?;
        json.map(|s| serde_json::from_str(&s).map_err(|e| e.to_string()))
            .transpose()
    }
    pub fn recover_onboarding(&self) -> Result<(), String> {
        self.initialize_onboarding()?;
        let runs: Vec<String> = {
            let c = self.lock()?;
            let mut s = c
                .prepare("SELECT record_json FROM client_onboarding_runs WHERE state='running'")
                .map_err(db_error)?;
            s.query_map([], |r| r.get(0))
                .map_err(db_error)?
                .collect::<Result<_, _>>()
                .map_err(db_error)?
        };
        for json in runs {
            let mut r: Run = serde_json::from_str(&json).map_err(|e| e.to_string())?;
            r.state = "interrupted".into();
            r.error=Some("Forge closed before this run finished. Its evidence is preserved; start a new run to retry.".into());
            self.save_onboarding(&r, false)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn onboarding_reservation_recovery_and_terminal_replacement() {
        let root = std::env::temp_dir().join(format!("forge-onboarding-db-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let db = Database::open(&root.join("history.sqlite")).unwrap();
        db.initialize_onboarding().unwrap();
        let project = db
            .upsert_project(&crate::workspace::WorkspaceStatus {
                name: "Fixture".into(),
                workspace_path: root.to_string_lossy().into(),
                workspace_kind: "folder".into(),
                branch: String::new(),
                is_dirty: false,
            })
            .unwrap();
        let mut run = Run {
            id: "one".into(),
            project_id: project.id.clone(),
            state: "running".into(),
            phase: "Plan".into(),
            created_at: "2026-11-01T00:00:00Z".into(),
            directory: root.to_string_lossy().into(),
            input_hash: "fixture".into(),
            calls: 0,
            observed_tokens: 0,
            decision: String::new(),
            error: None,
            artifacts: vec![],
        };
        db.save_onboarding(&run, true).unwrap();
        run.id = "two".into();
        assert!(db.save_onboarding(&run, true).is_err());
        db.recover_onboarding().unwrap();
        let recovered = db.latest_onboarding(&project.id).unwrap().unwrap();
        assert_eq!(recovered.state, "interrupted");
        assert!(recovered.error.is_some());
        run.created_at = "2026-11-01T00:01:00Z".into();
        db.save_onboarding(&run, true).unwrap();
        run.state = "cancelled".into();
        db.save_onboarding(&run, false).unwrap();
        assert_eq!(
            db.latest_onboarding(&project.id).unwrap().unwrap().state,
            "cancelled"
        );
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn onboarding_history_does_not_block_project_deletion() {
        let root = std::env::temp_dir().join(format!("forge-onboarding-delete-{}", Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        let db = Database::open(&root.join("history.sqlite")).unwrap();
        db.initialize_onboarding().unwrap();
        let project_with_run = |name: &str| {
            let workspace = root.join(name);
            fs::create_dir(&workspace).unwrap();
            let project = db
                .upsert_project(&crate::workspace::WorkspaceStatus {
                    name: name.into(),
                    workspace_path: workspace.to_string_lossy().into(),
                    workspace_kind: "folder".into(),
                    branch: String::new(),
                    is_dirty: false,
                })
                .unwrap();
            db.save_onboarding(
                &Run {
                    id: format!("run-{name}"),
                    project_id: project.id.clone(),
                    state: "ready-for-review".into(),
                    phase: "Human decision".into(),
                    created_at: "2026-11-01T00:00:00Z".into(),
                    directory: workspace.to_string_lossy().into(),
                    input_hash: "fixture".into(),
                    calls: 3,
                    observed_tokens: 0,
                    decision: String::new(),
                    error: None,
                    artifacts: vec![],
                },
                true,
            )
            .unwrap();
            project
        };

        let deleted = project_with_run("deleted");
        db.delete_project_permanently(&deleted.id).unwrap();
        assert!(db.get_project(&deleted.id).is_err());
        assert!(db.latest_onboarding(&deleted.id).unwrap().is_none());

        let exported = project_with_run("exported");
        db.export_and_delete_project(&exported.id, &root.join("backup.json"))
            .unwrap();
        assert!(db.get_project(&exported.id).is_err());
        assert!(db.latest_onboarding(&exported.id).unwrap().is_none());

        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
}
