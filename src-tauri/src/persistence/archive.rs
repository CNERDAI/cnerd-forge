//! Project archive trust boundary and recoverable atomic export.
use super::*;
use std::{
    fs::File,
    io::{Read, Write},
    path::PathBuf,
};

pub(super) const MAX_ARCHIVE_BYTES: usize = 256 * 1024 * 1024;

struct BoundedEncoding {
    bytes: Vec<u8>,
    limit: usize,
}

impl Write for BoundedEncoding {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        if bytes.len() > self.limit.saturating_sub(self.bytes.len()) {
            return Err(std::io::Error::other(
                "A recoverable project archive cannot exceed its size limit (256 MiB in production).",
            ));
        }
        self.bytes.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn encode_with_limit(archive: &ProjectHistoryArchive, limit: usize) -> Result<Vec<u8>, String> {
    let mut writer = BoundedEncoding {
        bytes: Vec::new(),
        limit,
    };
    serde_json::to_writer_pretty(&mut writer, archive)
        .map_err(|error| format!("Project history could not be encoded: {error}"))?;
    Ok(writer.bytes)
}

pub(super) fn encode(archive: &ProjectHistoryArchive) -> Result<Vec<u8>, String> {
    encode_with_limit(archive, MAX_ARCHIVE_BYTES)
}

pub(super) fn protect_database_destination(
    connection: &Connection,
    destination: &Path,
) -> Result<(), String> {
    let Some(database) = connection
        .path()
        .filter(|path| !path.is_empty() && *path != ":memory:")
    else {
        return Ok(());
    };
    let database = Path::new(database)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let destination = if destination.exists() {
        destination.canonicalize().map_err(|e| e.to_string())?
    } else {
        destination
            .parent()
            .filter(|path| !path.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()
            .map_err(|e| e.to_string())?
            .join(
                destination
                    .file_name()
                    .ok_or("Choose an archive filename.")?,
            )
    };
    let database_name = database.to_string_lossy();
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let protected = format!("{database_name}{suffix}");
        if destination.to_string_lossy() == protected
            || (cfg!(any(windows, target_os = "macos"))
                && destination
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&protected))
        {
            return Err("An archive cannot replace the active database or its journals. Choose a separate archive file.".into());
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(source), Ok(target)) = (fs::metadata(&database), fs::metadata(&destination))
            && source.dev() == target.dev()
            && source.ino() == target.ino()
        {
            return Err("An archive cannot replace a link to the active database.".into());
        }
    }
    Ok(())
}

pub(super) fn read_bounded(mut reader: impl Read, limit: usize) -> Result<Vec<u8>, String> {
    let mut result = Vec::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let count = reader
            .read(&mut buffer[..(limit - result.len()).saturating_add(1).min(64 * 1024)])
            .map_err(|error| format!("Project history could not be read: {error}"))?;
        if count == 0 {
            return Ok(result);
        }
        if count > limit - result.len() {
            return Err("Project archives cannot exceed 256 MiB.".into());
        }
        result.extend_from_slice(&buffer[..count]);
    }
}

pub(super) fn read(path: &Path) -> Result<ProjectHistoryArchive, String> {
    let file = File::open(path)
        .map_err(|error| format!("Project history could not be opened: {error}"))?;
    let metadata = file.metadata().map_err(|error| error.to_string())?;
    if !metadata.is_file() {
        return Err("Choose a regular project-history archive file.".into());
    }
    if metadata.len() > MAX_ARCHIVE_BYTES as u64 {
        return Err("Project archives cannot exceed 256 MiB.".into());
    }
    let encoded = read_bounded(file, MAX_ARCHIVE_BYTES)?;
    serde_json::from_slice(&encoded)
        .map_err(|error| format!("This is not a valid CNERD project-history archive: {error}"))
}

fn reference_exists(
    archive: &ProjectHistoryArchive,
    identities: &BTreeMap<String, BTreeSet<String>>,
    table: &str,
    column: &str,
    value: &Value,
) -> bool {
    if table == "projects" {
        return column == "id" && value.as_str() == Some(&archive.project.id);
    }
    column == "id"
        && value.as_str().is_some_and(|id| {
            identities
                .get(table)
                .is_some_and(|values| values.contains(id))
        })
}

pub(super) fn validate(
    connection: &Connection,
    archive: &ProjectHistoryArchive,
) -> Result<(), String> {
    if archive.format != PROJECT_ARCHIVE_FORMAT || !matches!(archive.version, 1..=4) {
        return Err("Expected cnerd-project-history archive version 1, 2, 3, or 4.".into());
    }
    if archive.project.id.trim().is_empty() || archive.project.id.chars().any(char::is_control) {
        return Err("The archive project identity is invalid.".into());
    }
    let identities = archive
        .tables
        .iter()
        .map(|(table, rows)| {
            (
                table.clone(),
                rows.iter()
                    .filter_map(|row| row.get("id").and_then(Value::as_str).map(str::to_string))
                    .collect::<BTreeSet<_>>(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    let rows_by_id = archive
        .tables
        .iter()
        .map(|(table, rows)| {
            (
                table.as_str(),
                rows.iter()
                    .filter_map(|row| row.get("id").and_then(Value::as_str).map(|id| (id, row)))
                    .collect::<BTreeMap<_, _>>(),
            )
        })
        .collect::<BTreeMap<_, _>>();
    for (table, rows) in &archive.tables {
        if !PROJECT_ARCHIVE_IMPORT_ORDER.contains(&table.as_str()) {
            return Err(format!("Unsupported archive table: {table}."));
        }
        let columns = table_columns(connection, table)?;
        let mut info = connection
            .prepare(&format!("PRAGMA table_info({table})"))
            .map_err(db_error)?;
        let primary_columns = info
            .query_map([], |row| {
                Ok((row.get::<_, String>(1)?, row.get::<_, i64>(5)?))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?
            .into_iter()
            .filter(|(_, position)| *position > 0)
            .map(|(name, _)| name)
            .collect::<Vec<_>>();
        let mut keys = BTreeSet::new();
        let mut foreign = connection
            .prepare(&format!("PRAGMA foreign_key_list({table})"))
            .map_err(db_error)?;
        let references = foreign
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })
            .map_err(db_error)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(db_error)?;
        for row in rows {
            if row.is_empty() || row.keys().any(|column| !columns.contains(column)) {
                return Err(format!("Invalid archive fields in {table}."));
            }
            for value in row.values() {
                json_to_sql_value(value)?;
            }
            let key = primary_columns
                .iter()
                .map(|column| {
                    row.get(column)
                        .cloned()
                        .ok_or_else(|| format!("Missing {table}.{column}."))
                })
                .collect::<Result<Vec<_>, _>>()?;
            if key.iter().any(|value| {
                !value.as_str().is_some_and(|id| {
                    !id.is_empty() && id.len() <= 4096 && !id.chars().any(char::is_control)
                })
            }) || !keys.insert(serde_json::to_string(&key).map_err(|e| e.to_string())?)
            {
                return Err(format!("Duplicate or empty archive identity in {table}."));
            }
            if columns.iter().any(|column| column == "project_id")
                && row.get("project_id").and_then(Value::as_str)
                    != Some(archive.project.id.as_str())
            {
                return Err(format!(
                    "{table} contains a row outside the imported project."
                ));
            }
            if table == "settings"
                && !row.get("key").and_then(Value::as_str).is_some_and(|key| {
                    key.strip_prefix(&format!("creator_prompt:{}:", archive.project.id))
                        .is_some_and(|kind| crate::creator_prompts::validate_kind(kind).is_ok())
                })
            {
                return Err(
                    "Archives may contain only the imported project's creator-prompt settings."
                        .into(),
                );
            }
            for (target, column, target_column) in &references {
                if let Some(value) = row.get(column).filter(|value| !value.is_null()) {
                    if column == "environment_id" && value.as_str() == Some("") {
                        continue;
                    } // Legacy backfill.
                    if !reference_exists(archive, &identities, target, target_column, value) {
                        return Err(format!(
                            "{table}.{column} references data outside the archive."
                        ));
                    }
                }
            }
            if table == "ask_codex_history" {
                // Deleted links are historical identifiers. A live link must be in this archive.
                for (column, target) in [
                    ("session_id", "agent_sessions"),
                    ("run_id", "task_runs"),
                    ("proposal_id", "definition_proposals"),
                ] {
                    let Some(value) = row.get(column).filter(|value| !value.is_null()) else {
                        continue;
                    };
                    let id = value
                        .as_str()
                        .ok_or_else(|| format!("Invalid {table}.{column}."))?;
                    if !id.is_empty()
                        && !reference_exists(archive, &identities, target, "id", value)
                        && connection
                            .query_row(
                                &format!("SELECT EXISTS(SELECT 1 FROM {target} WHERE id=?1)"),
                                [id],
                                |row| row.get::<_, bool>(0),
                            )
                            .map_err(db_error)?
                    {
                        return Err(format!(
                            "{table}.{column} references data outside the archive."
                        ));
                    }
                }
            }
            if table == "client_onboarding_runs" {
                onboarding::validate_archive_row(row, &archive.project.id)?;
            }
            if table == "quality_tasks" {
                let task: crate::quality::QualityTask = serde_json::from_str(
                    row.get("document")
                        .and_then(Value::as_str)
                        .ok_or("Missing quality document")?,
                )
                .map_err(|e| e.to_string())?;
                if Some(task.id.as_str()) != row.get("id").and_then(Value::as_str)
                    || task.project_id != archive.project.id
                    || Some(task.session_id.as_str())
                        != row.get("session_id").and_then(Value::as_str)
                    || !reference_exists(
                        archive,
                        &identities,
                        "environments",
                        "id",
                        &Value::String(task.environment_id.clone()),
                    )
                {
                    return Err("Invalid quality task ownership".into());
                }
                for id in &task.run_ids {
                    let linked = rows_by_id
                        .get("task_runs")
                        .and_then(|rows| rows.get(id.as_str()))
                        .ok_or("Missing quality run")?;
                    if linked.get("session_id").and_then(Value::as_str)
                        != Some(task.session_id.as_str())
                    {
                        return Err("Cross-session quality evidence".into());
                    }
                }
                for requirement in match task.stage.as_deref() {
                    Some(stage) => crate::quality::stage_requirements(stage, &task.profile)?,
                    None => crate::quality::requirements(&task.profile),
                } {
                    if !task
                        .requirements
                        .iter()
                        .any(|r| r.id == requirement.id && r.review == requirement.review)
                    {
                        return Err("Archive omits a baseline quality requirement".into());
                    }
                }
            }
            // A closed graph must also preserve each operational parent relationship.
            let relationships: &[(&str, &str, &str, &str)] = match table.as_str() {
                "approvals" => &[
                    ("event_id", "agent_events", "run_id", "run_id"),
                    ("run_id", "task_runs", "session_id", "session_id"),
                ],
                "ask_codex_history" => &[
                    ("run_id", "task_runs", "session_id", "session_id"),
                    ("proposal_id", "definition_proposals", "run_id", "run_id"),
                ],
                "workflow_steps" | "workflow_step_attempts" => {
                    &[("run_id", "task_runs", "session_id", "session_id")]
                }
                "collaboration_runs" => &[
                    (
                        "finalizer_participant_id",
                        "collaboration_participants",
                        "workflow_run_id",
                        "id",
                    ),
                    (
                        "writer_participant_id",
                        "collaboration_participants",
                        "workflow_run_id",
                        "id",
                    ),
                ],
                "workflow_artifacts" => &[(
                    "participant_id",
                    "collaboration_participants",
                    "workflow_run_id",
                    "workflow_run_id",
                )],
                "collaboration_events" => &[
                    (
                        "participant_id",
                        "collaboration_participants",
                        "workflow_run_id",
                        "workflow_run_id",
                    ),
                    (
                        "source_participant_id",
                        "collaboration_participants",
                        "workflow_run_id",
                        "workflow_run_id",
                    ),
                    (
                        "target_participant_id",
                        "collaboration_participants",
                        "workflow_run_id",
                        "workflow_run_id",
                    ),
                    (
                        "artifact_id",
                        "workflow_artifacts",
                        "workflow_run_id",
                        "workflow_run_id",
                    ),
                ],
                _ => &[],
            };
            for (reference, target, target_parent, local_parent) in relationships {
                if let (Some(id), Some(parent)) = (
                    row.get(*reference).and_then(Value::as_str),
                    row.get(*local_parent)
                        .filter(|value| !value.is_null() && value.as_str() != Some("")),
                ) {
                    let linked = rows_by_id.get(target).and_then(|rows| rows.get(id));
                    // Ask Codex history retains the identities of deleted session artifacts.
                    if linked.is_none() && table == "ask_codex_history" {
                        continue;
                    }
                    if linked.and_then(|target| target.get(*target_parent)) != Some(parent) {
                        return Err(format!(
                            "Inconsistent archive ownership in {table}.{reference}."
                        ));
                    }
                }
            }
            // Relationships intentionally stored without SQL foreign keys still belong to this graph.
            for (column, target) in match table.as_str() {
                "agent_sessions" => &[
                    ("environment_id", "environments"),
                    ("workflow_run_id", "collaboration_runs"),
                    ("workflow_participant_id", "collaboration_participants"),
                ][..],
                "approvals" => &[("session_id", "agent_sessions")][..],
                "collaboration_runs" => &[
                    ("finalizer_participant_id", "collaboration_participants"),
                    ("writer_participant_id", "collaboration_participants"),
                ][..],
                _ => &[][..],
            } {
                if let Some(value) = row
                    .get(*column)
                    .filter(|value| !value.is_null() && value.as_str() != Some(""))
                    && !reference_exists(archive, &identities, target, "id", value)
                {
                    return Err(format!(
                        "{table}.{column} references data outside the archive."
                    ));
                }
            }
            if let Some(state) = row.get("state") {
                let allowed = match table.as_str() {
                    "environments" => &[
                        "creating", "ready", "archived", "missing", "locked", "error", "removed",
                    ][..],
                    "agent_sessions" => &[
                        "ready",
                        "active",
                        "closed",
                        "failed",
                        "stopping",
                        "shutdown_failed",
                        "ended",
                    ][..],
                    "task_runs" => &["running", "completed", "failed", "cancelled"][..],
                    "approvals" => &[
                        "pending",
                        "approved",
                        "rejected",
                        "cancelled",
                        "delivery_uncertain",
                    ][..],
                    "scheduled_workflows" => &["active", "paused", "completed"][..],
                    "scheduled_workflow_runs" => {
                        &["pending", "dispatched", "completed", "ended", "skipped"][..]
                    }
                    "delivery_workflows" => &["active", "completed", "ended"][..],
                    "workflow_steps" => &[
                        "blocked",
                        "ready",
                        "running",
                        "awaiting_checkpoint",
                        "completed",
                        "failed",
                        "ended",
                    ][..],
                    "workflow_step_attempts" => &[
                        "running",
                        "awaiting_checkpoint",
                        "completed",
                        "failed",
                        "cancelled",
                        "ended",
                    ][..],
                    "conversation_compressions" => {
                        &["requested", "pending", "running", "completed", "failed"][..]
                    }
                    _ => &[][..],
                };
                if !allowed.is_empty()
                    && !state.as_str().is_some_and(|state| allowed.contains(&state))
                {
                    return Err(format!("Invalid execution state in {table}."));
                }
            }
            if table == "environments" {
                let kind = row
                    .get("kind")
                    .and_then(Value::as_str)
                    .ok_or("Missing archive environment kind.")?;
                if !matches!(kind, "primary" | "managed_worktree")
                    || (kind == "primary"
                        && row.get("id").and_then(Value::as_str)
                            != Some(format!("primary:{}", archive.project.id).as_str()))
                {
                    return Err("Invalid archive environment identity or kind.".into());
                }
            }
        }
    }
    Ok(())
}

pub(super) fn make_inert(
    transaction: &rusqlite::Transaction<'_>,
    project_id: &str,
) -> Result<(), String> {
    let timestamp = now();
    for (table, terminal, inactive, ended_column) in [
        (
            "agent_sessions",
            "'closed','failed','ended'",
            "closed",
            "ended_at",
        ),
        (
            "task_runs",
            "'completed','failed','cancelled'",
            "cancelled",
            "ended_at",
        ),
        (
            "conversation_compressions",
            "'completed','failed'",
            "failed",
            "completed_at",
        ),
        (
            "delivery_workflows",
            "'completed','ended'",
            "ended",
            "completed_at",
        ),
        (
            "workflow_steps",
            "'completed','failed','ended'",
            "ended",
            "completed_at",
        ),
        (
            "workflow_step_attempts",
            "'completed','failed','cancelled','ended'",
            "ended",
            "ended_at",
        ),
        (
            "collaboration_runs",
            "'completed','failed','cancelled'",
            "paused",
            "",
        ),
        (
            "scheduled_workflow_runs",
            "'completed','ended','skipped'",
            "ended",
            "completed_at",
        ),
    ] {
        let condition = PROJECT_ARCHIVE_TABLES
            .iter()
            .find(|(name, _)| *name == table)
            .ok_or("Missing archive ownership filter.")?
            .1;
        let ended = if ended_column.is_empty() {
            String::new()
        } else {
            format!(", {ended_column}=COALESCE({ended_column}, ?2)")
        };
        let sql = format!(
            "UPDATE {table} SET state='{inactive}'{ended} WHERE ({condition}) AND state NOT IN ({terminal})"
        );
        if ended_column.is_empty() {
            transaction.execute(&sql, [project_id]).map_err(db_error)?;
        } else {
            transaction
                .execute(&sql, params![project_id, timestamp])
                .map_err(db_error)?;
        }
    }
    transaction
        .execute(
            "UPDATE agent_sessions SET approval_mode='manual' WHERE project_id=?1",
            [project_id],
        )
        .map_err(db_error)?;
    onboarding::make_inert(transaction, project_id)?;
    transaction.execute("UPDATE approvals SET state='cancelled',resolved_at=COALESCE(resolved_at,?2) WHERE run_id IN (SELECT tr.id FROM task_runs tr JOIN agent_sessions s ON s.id=tr.session_id WHERE s.project_id=?1) AND state IN ('pending','delivery_uncertain')",params![project_id,timestamp]).map_err(db_error)?;
    transaction.execute("UPDATE workflow_steps SET auto_continue=0 WHERE workflow_id IN (SELECT id FROM delivery_workflows WHERE project_id=?1)",[project_id]).map_err(db_error)?;
    transaction.execute("UPDATE scheduled_workflows SET state=CASE WHEN state='completed' THEN state ELSE 'paused' END,approval_policy='manual' WHERE project_id=?1",[project_id]).map_err(db_error)?;
    transaction
        .execute(
            "UPDATE collaboration_runs SET approval_policy='manual' WHERE project_id=?1",
            [project_id],
        )
        .map_err(db_error)?;
    transaction.execute("UPDATE ask_codex_history SET state='failed',error_summary='Imported historical operation; execution was not resumed.' WHERE project_id=?1 AND state='running'",[project_id]).map_err(db_error)?;
    Ok(())
}

pub(super) fn snapshot_bytes(archive: &ProjectHistoryArchive) -> Result<Vec<u8>, String> {
    let mut value = serde_json::to_value(archive).map_err(|e| e.to_string())?;
    value["exportedAt"] = Value::Null;
    serde_json::to_vec(&value).map_err(|e| e.to_string())
}

pub(super) trait ArchiveIo {
    fn stage(&self, path: &Path, bytes: &[u8]) -> Result<(), String>;
    fn read(&self, path: &Path) -> Result<Vec<u8>, String>;
    fn replace(&self, source: &Path, destination: &Path) -> Result<(), String>;
    fn sync_parent(&self, destination: &Path) -> Result<(), String>;
}
pub(super) struct Filesystem;
impl ArchiveIo for Filesystem {
    fn stage(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(path).map_err(|e| e.to_string())?;
        file.write_all(bytes)
            .and_then(|_| file.sync_all())
            .map_err(|e| e.to_string())
    }
    fn read(&self, path: &Path) -> Result<Vec<u8>, String> {
        read_bounded(
            File::open(path).map_err(|e| e.to_string())?,
            MAX_ARCHIVE_BYTES,
        )
    }
    fn replace(&self, source: &Path, destination: &Path) -> Result<(), String> {
        #[cfg(not(windows))]
        {
            fs::rename(source, destination).map_err(|e| e.to_string())
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
            }
            let source = source
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>();
            let destination = destination
                .as_os_str()
                .encode_wide()
                .chain(Some(0))
                .collect::<Vec<_>>();
            if unsafe { MoveFileExW(source.as_ptr(), destination.as_ptr(), 0x1 | 0x8) } == 0 {
                Err(std::io::Error::last_os_error().to_string())
            } else {
                Ok(())
            }
        }
    }
    fn sync_parent(&self, destination: &Path) -> Result<(), String> {
        #[cfg(unix)]
        {
            File::open(destination.parent().unwrap_or(Path::new(".")))
                .and_then(|file| file.sync_all())
                .map_err(|e| e.to_string())
        }
        #[cfg(not(unix))]
        {
            let _ = destination;
            Ok(())
        } // Windows MoveFileExW uses WRITE_THROUGH.
    }
}

pub(super) struct ExportGuard<'a, I: ArchiveIo> {
    io: &'a I,
    destination: PathBuf,
    previous: Option<PathBuf>,
    staged: PathBuf,
    replaced: bool,
    committed: bool,
}
impl<I: ArchiveIo> ExportGuard<'_, I> {
    pub(super) fn commit(mut self) {
        self.committed = true;
        if let Some(previous) = &self.previous {
            let _ = fs::remove_file(previous);
        }
    }
}
impl<I: ArchiveIo> Drop for ExportGuard<'_, I> {
    fn drop(&mut self) {
        if !self.committed
            && self.replaced
            && let Some(previous) = &self.previous
        {
            // If restoration fails, retain the old backup and the verified new export for recovery.
            if self.io.replace(previous, &self.destination).is_ok() {
                let _ = self.io.sync_parent(&self.destination);
            }
        }
        let _ = fs::remove_file(&self.staged);
        if !self.replaced
            && let Some(previous) = &self.previous
        {
            let _ = fs::remove_file(previous);
        }
    }
}

pub(super) fn atomic_export<'a, I: ArchiveIo>(
    io: &'a I,
    destination: &Path,
    encoded: &[u8],
) -> Result<ExportGuard<'a, I>, String> {
    if encoded.len() > MAX_ARCHIVE_BYTES {
        return Err("A recoverable project archive cannot exceed 256 MiB.".into());
    }
    let parent = destination
        .parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    if !parent.is_dir() || destination.file_name().is_none() {
        return Err("Choose an archive file in an existing folder.".into());
    }
    let staged = parent.join(format!(".cnerd-archive-{}.tmp", Uuid::new_v4()));
    let previous = match fs::symlink_metadata(destination) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => {
            let backup = parent.join(format!(".cnerd-archive-{}.previous", Uuid::new_v4()));
            let copied = (|| -> Result<(), String> {
                let mut source = File::open(destination).map_err(|e| e.to_string())?;
                let mut options = fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                let mut target = options.open(&backup).map_err(|e| e.to_string())?;
                let count = std::io::copy(&mut source, &mut target).map_err(|e| e.to_string())?;
                target.sync_all().map_err(|e| e.to_string())?;
                let current = source.metadata().map_err(|e| e.to_string())?;
                if count != metadata.len()
                    || current.len() != metadata.len()
                    || current.modified().ok() != metadata.modified().ok()
                {
                    return Err(
                        "The previous archive changed while its recovery copy was created.".into(),
                    );
                }
                Ok(())
            })();
            if let Err(error) = copied {
                let _ = fs::remove_file(&backup);
                return Err(format!("Could not preserve the existing backup: {error}"));
            }
            Some(backup)
        }
        Ok(_) => {
            return Err(
                "The archive destination must be a regular file, not a directory or symlink."
                    .into(),
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.to_string()),
    };
    let mut guard = ExportGuard {
        io,
        destination: destination.to_path_buf(),
        previous,
        staged,
        replaced: false,
        committed: false,
    };
    io.stage(&guard.staged, encoded)?;
    if io.read(&guard.staged)? != encoded {
        return Err(
            "Archive staging readback verification failed; project data was retained.".into(),
        );
    }
    io.replace(&guard.staged, destination)?;
    guard.replaced = true;
    io.sync_parent(destination)?;
    if io.read(destination)? != encoded {
        return Err(
            "Archive destination readback verification failed; project data was retained.".into(),
        );
    }
    Ok(guard)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    struct Fixture {
        root: PathBuf,
        db: Database,
        project: Project,
    }
    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("cnerd-archive-{}", Uuid::new_v4()));
            fs::create_dir(&root).unwrap();
            fs::create_dir(root.join("workspace")).unwrap();
            let db = Database::open(&root.join("history.sqlite3")).unwrap();
            let project = db
                .upsert_project(&WorkspaceStatus {
                    name: "Archive fixture".into(),
                    workspace_path: root.join("workspace").to_string_lossy().into_owned(),
                    workspace_kind: "folder".into(),
                    branch: String::new(),
                    is_dirty: false,
                })
                .unwrap();
            Self { root, db, project }
        }
        fn snapshot(&self) -> ProjectHistoryArchive {
            build_project_archive(&self.db.lock().unwrap(), &self.project.id).unwrap()
        }
        fn session(&self) -> AgentSession {
            let preview = self
                .db
                .preview_agent_group_application(&self.project.id, SOFTWARE_DEVELOPMENT_GROUP_ID)
                .unwrap();
            self.db
                .commit_agent_group_application(
                    &self.project.id,
                    SOFTWARE_DEVELOPMENT_GROUP_ID,
                    &preview.preview_fingerprint,
                    r#"{"groupId":"cnerd:agent-group:software-development","revision":1}"#,
                    &[],
                    &[],
                )
                .unwrap();
            let profile = self.db.default_agent_profile(&self.project.id).unwrap();
            self.db
                .create_session(
                    &self.project.id,
                    "codex",
                    "archive-state-fixture",
                    &profile,
                    &[],
                )
                .unwrap()
        }
        fn save(&self, archive: &ProjectHistoryArchive) -> PathBuf {
            let path = self.root.join("input.json");
            fs::write(&path, serde_json::to_vec(archive).unwrap()).unwrap();
            path
        }
        fn destination_workspace(&self) -> WorkspaceStatus {
            let path = self.root.join("imported");
            fs::create_dir_all(&path).unwrap();
            WorkspaceStatus {
                name: "Imported".into(),
                workspace_path: path.to_string_lossy().into_owned(),
                workspace_kind: "folder".into(),
                branch: String::new(),
                is_dirty: false,
            }
        }
        fn reject(&self, archive: &ProjectHistoryArchive) {
            let input = self.save(archive);
            let workspace = self.destination_workspace();
            let target =
                Database::open(&self.root.join(format!("target-{}.sqlite3", Uuid::new_v4())))
                    .unwrap();
            assert!(
                validate(&target.lock().unwrap(), &self.snapshot()).is_ok(),
                "The unmodified archive must be valid in a fresh target"
            );
            let before = target.list_projects().unwrap().len();
            let prepared = Cell::new(false);
            assert!(
                target
                    .import_project_archive_prepared(&input, &workspace, || {
                        prepared.set(true);
                        Ok(None)
                    })
                    .is_err()
            );
            assert!(
                !prepared.get(),
                "Guidance preparation must follow complete validation"
            );
            assert_eq!(target.list_projects().unwrap().len(), before);
            assert_eq!(fs::read_dir(workspace.workspace_path).unwrap().count(), 0);
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }
    #[test]
    fn rejects_foreign_project_and_global_settings_without_preparing_workspace() {
        for mutation in 0..3 {
            let fixture = Fixture::new();
            let mut snapshot = fixture.snapshot();
            match mutation {
                0 => {
                    snapshot.tables.get_mut("environments").unwrap()[0]
                        .insert("project_id".into(), json!("other-project"));
                }
                1 => {
                    snapshot.tables.insert(
                        "settings".into(),
                        vec![BTreeMap::from([
                            ("key".into(), json!("runtime.max_live_sessions")),
                            ("value".into(), json!("5")),
                        ])],
                    );
                }
                _ => {
                    snapshot
                        .tables
                        .insert("unsupported_future_table".into(), vec![]);
                }
            }
            fixture.reject(&snapshot);
        }
    }
    #[test]
    fn rejects_duplicate_ids_and_cross_project_environment_references() {
        let fixture = Fixture::new();
        let mut snapshot = fixture.snapshot();
        let environments = snapshot.tables.get_mut("environments").unwrap();
        environments.push(environments[0].clone());
        fixture.reject(&snapshot);
        let mut snapshot = fixture.snapshot();
        let mut row = ArchiveRow::from([
            ("id".into(), json!("session-malicious")),
            ("project_id".into(), json!(fixture.project.id)),
            ("environment_id".into(), json!("other-environment")),
        ]);
        row.insert("provider_id".into(), json!("codex"));
        snapshot.tables.insert("agent_sessions".into(), vec![row]);
        fixture.reject(&snapshot);
    }
    #[test]
    fn valid_v1_v2_v3_archives_round_trip_and_creator_settings_stay_scoped() {
        for version in [1, 2, 3] {
            let fixture = Fixture::new();
            let mut snapshot = fixture.snapshot();
            snapshot.version = version;
            snapshot.tables.insert(
                "settings".into(),
                vec![BTreeMap::from([
                    (
                        "key".into(),
                        json!(format!("creator_prompt:{}:agent", fixture.project.id)),
                    ),
                    ("value".into(), json!("Safe project prompt")),
                ])],
            );
            let input = fixture.save(&snapshot);
            let workspace = fixture.destination_workspace();
            fixture
                .db
                .delete_project_permanently(&fixture.project.id)
                .unwrap();
            let imported = fixture
                .db
                .import_project_archive(&input, &workspace)
                .unwrap();
            assert_eq!(imported.id, fixture.project.id);
            let exported =
                build_project_archive(&fixture.db.lock().unwrap(), &imported.id).unwrap();
            assert_eq!(
                exported.tables["settings"][0]["value"],
                "Safe project prompt"
            );
        }
    }
    #[test]
    fn oversized_sparse_and_truncated_archives_do_not_mutate_data() {
        let fixture = Fixture::new();
        let path = fixture.root.join("too-large.json");
        let file = File::create(&path).unwrap();
        file.set_len(MAX_ARCHIVE_BYTES as u64 + 1).unwrap();
        assert!(read(&path).unwrap_err().contains("256 MiB"));
        fs::write(&path, b"{\"format\":").unwrap();
        assert!(read(&path).is_err());
        assert_eq!(fixture.db.list_projects().unwrap().len(), 1);
        assert_eq!(read_bounded(&b"1234"[..], 4).unwrap(), b"1234");
        assert!(read_bounded(&b"12345"[..], 4).is_err());
    }
    #[test]
    fn guidance_and_commit_failures_leave_database_and_workspace_unchanged() {
        let fixture = Fixture::new();
        let input = fixture.save(&fixture.snapshot());
        let workspace = fixture.destination_workspace();
        let target = Database::open(&fixture.root.join("target.sqlite3")).unwrap();
        assert!(
            target
                .import_project_archive_prepared(&input, &workspace, || Err(
                    "injected guidance permission failure".into()
                ))
                .is_err()
        );
        assert!(target.list_projects().unwrap().is_empty());
        unsafe extern "C" fn deny_commit(
            _: *mut std::ffi::c_void,
            action: std::ffi::c_int,
            first: *const std::ffi::c_char,
            _: *const std::ffi::c_char,
            _: *const std::ffi::c_char,
            _: *const std::ffi::c_char,
        ) -> std::ffi::c_int {
            if action == rusqlite::ffi::SQLITE_TRANSACTION
                && !first.is_null()
                && unsafe { std::ffi::CStr::from_ptr(first) }.to_bytes() == b"COMMIT"
            {
                rusqlite::ffi::SQLITE_DENY
            } else {
                rusqlite::ffi::SQLITE_OK
            }
        }
        {
            let connection = target.lock().unwrap();
            assert_eq!(
                unsafe {
                    rusqlite::ffi::sqlite3_set_authorizer(
                        connection.handle(),
                        Some(deny_commit),
                        std::ptr::null_mut(),
                    )
                },
                rusqlite::ffi::SQLITE_OK
            );
        }
        let guidance = Path::new(&workspace.workspace_path).join("AGENTS.md");
        assert!(
            target
                .import_project_archive_prepared(&input, &workspace, || {
                    fs::write(&guidance, "disposable guidance").unwrap();
                    Ok(Some(guidance.clone()))
                })
                .is_err()
        );
        assert!(target.list_projects().unwrap().is_empty());
        assert!(!guidance.exists());
    }
    struct FaultIo {
        fault: &'static str,
        reads: Cell<usize>,
    }
    impl ArchiveIo for FaultIo {
        fn stage(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
            if self.fault == "write" {
                File::create(path).unwrap().write_all(b"partial").unwrap();
                return Err("injected disk-full/write failure".into());
            }
            Filesystem.stage(path, bytes)
        }
        fn read(&self, path: &Path) -> Result<Vec<u8>, String> {
            let count = self.reads.get() + 1;
            self.reads.set(count);
            if self.fault == "readback" || (self.fault == "destination" && count == 2) {
                return Ok(b"corrupt readback".to_vec());
            }
            Filesystem.read(path)
        }
        fn replace(&self, source: &Path, destination: &Path) -> Result<(), String> {
            if self.fault == "rename" {
                return Err("injected rename/permission failure".into());
            }
            Filesystem.replace(source, destination)
        }
        fn sync_parent(&self, destination: &Path) -> Result<(), String> {
            if self.fault == "sync" {
                return Err("injected directory synchronization failure".into());
            }
            Filesystem.sync_parent(destination)
        }
    }
    #[test]
    fn failed_export_never_deletes_project_or_damages_previous_backup() {
        for fault in ["write", "readback", "destination", "rename", "sync"] {
            let fixture = Fixture::new();
            let destination = fixture.root.join("backup.json");
            fs::write(&destination, b"ORIGINAL BACKUP").unwrap();
            let io = FaultIo {
                fault,
                reads: Cell::new(0),
            };
            let before = snapshot_bytes(&fixture.snapshot()).unwrap();
            assert!(
                fixture
                    .db
                    .export_and_delete_project_with_io(&fixture.project.id, &destination, &io)
                    .is_err(),
                "{fault}"
            );
            assert_eq!(
                fs::read(&destination).unwrap(),
                b"ORIGINAL BACKUP",
                "{fault}"
            );
            assert_eq!(
                snapshot_bytes(&fixture.snapshot()).unwrap(),
                before,
                "{fault}"
            );
        }
    }
    #[test]
    fn verified_export_and_delete_restores_equivalent_project_history() {
        let fixture = Fixture::new();
        let destination = fixture.root.join("backup.json");
        let snapshot = fixture.snapshot();
        fixture
            .db
            .export_and_delete_project(&fixture.project.id, &destination)
            .unwrap();
        assert!(fixture.db.get_project(&fixture.project.id).is_err());
        let parsed = read(&destination).unwrap();
        assert_eq!(
            snapshot_bytes(&parsed).unwrap(),
            snapshot_bytes(&snapshot).unwrap()
        );
        fixture
            .db
            .import_project_archive(&destination, &fixture.destination_workspace())
            .unwrap();
        assert_eq!(
            fixture.db.get_project(&fixture.project.id).unwrap().id,
            fixture.project.id
        );
    }

    #[test]
    fn real_uncertain_approval_and_requested_compression_export_delete_import_are_recoverable() {
        let fixture = Fixture::new();
        let session = fixture.session();
        let run_id = Uuid::new_v4().to_string();
        fixture.db.lock().unwrap().execute("INSERT INTO task_runs(id,session_id,prompt,state,started_at) VALUES(?1,?2,'fixture','running',?3)", params![run_id,session.id,now()]).unwrap();
        fixture.db.record_runtime_message(&run_id, &json!({"id":17,"method":"item/commandExecution/requestApproval","params":{"command":"git status"}})).unwrap();
        fixture
            .db
            .resolve_approval(&run_id, &json!(17), "approved")
            .unwrap();
        fixture
            .db
            .mark_approval_delivery_uncertain(&run_id, &json!(17), "Fixture delivery failed")
            .unwrap();
        fixture
            .db
            .mark_run_cancelled(&run_id, "Fixture stopped")
            .unwrap();
        let compression = fixture
            .db
            .create_conversation_compression(&session.id)
            .unwrap();
        assert_eq!(compression.state, "requested");
        assert_eq!(
            fixture.db.run_history(&run_id).unwrap().approvals[0].state,
            "delivery_uncertain"
        );
        let destination = fixture.root.join("recoverable.json");
        fixture
            .db
            .export_and_delete_project(&fixture.project.id, &destination)
            .unwrap();
        assert!(fixture.db.get_project(&fixture.project.id).is_err());
        fixture
            .db
            .import_project_archive(&destination, &fixture.destination_workspace())
            .unwrap();
        let history = fixture.db.run_history(&run_id).unwrap();
        assert_eq!(history.approvals[0].state, "cancelled");
        assert_eq!(
            fixture.db.list_session_compressions(&session.id).unwrap()[0].state,
            "failed"
        );
        assert_eq!(fixture.db.get_session(&session.id).unwrap().state, "closed");
    }

    #[test]
    fn invalid_export_snapshot_preserves_project_and_existing_archive() {
        let fixture = Fixture::new();
        let session = fixture.session();
        fixture
            .db
            .lock()
            .unwrap()
            .execute(
                "UPDATE agent_sessions SET state='unknown-fixture-state' WHERE id=?1",
                [&session.id],
            )
            .unwrap();
        let destination = fixture.root.join("previous.json");
        fs::write(&destination, b"previous recoverable backup").unwrap();
        assert!(
            fixture
                .db
                .export_project_archive(&fixture.project.id, &destination)
                .is_err()
        );
        assert!(
            fixture
                .db
                .export_and_delete_project(&fixture.project.id, &destination)
                .is_err()
        );
        assert!(fixture.db.get_project(&fixture.project.id).is_ok());
        assert_eq!(
            fs::read(destination).unwrap(),
            b"previous recoverable backup"
        );
    }

    #[test]
    fn serialization_enforces_the_limit_during_output_and_accepts_exact_boundary() {
        let fixture = Fixture::new();
        let archive = fixture.snapshot();
        let expected = serde_json::to_vec_pretty(&archive).unwrap();
        assert_eq!(
            encode_with_limit(&archive, expected.len()).unwrap(),
            expected
        );
        assert!(encode_with_limit(&archive, expected.len() - 1).is_err());
        let mut writer = BoundedEncoding {
            bytes: Vec::new(),
            limit: 8,
        };
        assert!(writer.write_all(&[0; 9]).is_err());
        assert!(writer.bytes.is_empty());
    }
    #[test]
    fn archive_destination_cannot_replace_database_or_wal_files() {
        let fixture = Fixture::new();
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let destination = fixture.root.join(format!("history.sqlite3{suffix}"));
            assert!(
                fixture
                    .db
                    .export_and_delete_project(&fixture.project.id, &destination)
                    .is_err()
            );
            assert!(fixture.db.get_project(&fixture.project.id).is_ok());
        }
    }
    #[test]
    fn sqlite_writer_lock_prevents_project_changes_between_snapshot_and_delete() {
        struct CompetingWriter {
            db_path: PathBuf,
            project_id: String,
            refused: Cell<bool>,
        }
        impl ArchiveIo for CompetingWriter {
            fn stage(&self, path: &Path, bytes: &[u8]) -> Result<(), String> {
                let connection = Connection::open(&self.db_path).unwrap();
                connection.busy_timeout(std::time::Duration::ZERO).unwrap();
                let error = connection
                    .execute(
                        "UPDATE projects SET name='Changed' WHERE id=?1",
                        [&self.project_id],
                    )
                    .unwrap_err();
                self.refused.set(matches!(error,rusqlite::Error::SqliteFailure(code,_) if code.code==rusqlite::ErrorCode::DatabaseBusy));
                Filesystem.stage(path, bytes)
            }
            fn read(&self, path: &Path) -> Result<Vec<u8>, String> {
                Filesystem.read(path)
            }
            fn replace(&self, source: &Path, destination: &Path) -> Result<(), String> {
                Filesystem.replace(source, destination)
            }
            fn sync_parent(&self, destination: &Path) -> Result<(), String> {
                Filesystem.sync_parent(destination)
            }
        }
        let fixture = Fixture::new();
        let io = CompetingWriter {
            db_path: fixture.root.join("history.sqlite3"),
            project_id: fixture.project.id.clone(),
            refused: Cell::new(false),
        };
        fixture
            .db
            .export_and_delete_project_with_io(
                &fixture.project.id,
                &fixture.root.join("backup.json"),
                &io,
            )
            .unwrap();
        assert!(io.refused.get());
    }
    #[test]
    fn imported_running_sessions_and_runs_are_inert() {
        let fixture = Fixture::new();
        let preview = fixture
            .db
            .preview_agent_group_application(&fixture.project.id, SOFTWARE_DEVELOPMENT_GROUP_ID)
            .unwrap();
        fixture
            .db
            .commit_agent_group_application(
                &fixture.project.id,
                SOFTWARE_DEVELOPMENT_GROUP_ID,
                &preview.preview_fingerprint,
                r#"{"groupId":"cnerd:agent-group:software-development","revision":1}"#,
                &[],
                &[],
            )
            .unwrap();
        let profile = fixture
            .db
            .default_agent_profile(&fixture.project.id)
            .unwrap();
        let session = fixture
            .db
            .create_session(&fixture.project.id, "codex", "qa-inert", &profile, &[])
            .unwrap();
        let run_id = Uuid::new_v4().to_string();
        {
            let connection = fixture.db.lock().unwrap();
            connection.execute("INSERT INTO task_runs(id,session_id,prompt,state,started_at) VALUES(?1,?2,'fixture','running',?3)",params![run_id,session.id,now()]).unwrap();
        }
        let input = fixture.save(&fixture.snapshot());
        fixture
            .db
            .delete_project_permanently(&fixture.project.id)
            .unwrap();
        fixture
            .db
            .import_project_archive(&input, &fixture.destination_workspace())
            .unwrap();
        let history = fixture.db.run_history(&run_id).unwrap();
        assert_eq!(history.run.state, "cancelled");
        assert!(history.run.ended_at.is_some());
        assert_eq!(fixture.db.get_session(&session.id).unwrap().state, "closed");
    }
}
