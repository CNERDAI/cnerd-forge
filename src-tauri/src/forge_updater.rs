use super::*;
use crate::core::{Project, ProjectSetupFile};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum UpdateAction {
    Link,
    Publish,
    Replace,
    Promote,
    RecordSharedVersion,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateTarget {
    project_id: String,
    kind: String,
    master_id: String,
    path: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct MasterMatch {
    id: String,
    name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CopyStatus {
    project_id: String,
    project_name: String,
    name: String,
    path: String,
    status: &'static str,
    masters: Vec<MasterMatch>,
    issue: Option<String>,
    can_import: bool,
    can_promote: bool,
    needs_recovery: bool,
}

#[derive(Serialize)]
pub(crate) struct UpdateInventory {
    copies: Vec<CopyStatus>,
    warnings: Vec<String>,
    writable: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdatePreview {
    token: String,
    status: &'static str,
    master_path: String,
    project_path: String,
    files: Vec<ComparedFile>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ComparedFile {
    path: String,
    status: &'static str,
    master: Option<String>,
    project: Option<String>,
    master_mode: Option<u32>,
    project_mode: Option<u32>,
}

#[derive(Serialize)]
pub(crate) struct UpdateOutcome {
    warning: Option<String>,
}

fn validate_kind(kind: &str) -> Result<(), String> {
    match kind {
        "agent" | "skill" => Ok(()),
        _ => Err("Choose agents or skills.".into()),
    }
}

fn name_key(name: &str) -> String {
    name.trim().to_lowercase()
}

fn destination(kind: &str, definition: &str) -> Result<String, String> {
    let path = Path::new(definition);
    let parts: Vec<_> = path.components().collect();
    let normal = |index: usize| match parts.get(index) {
        Some(Component::Normal(part)) => part.to_str(),
        _ => None,
    };
    let path = match (
        kind,
        normal(0),
        normal(1),
        normal(2),
        normal(3),
        parts.len(),
    ) {
        ("agent", Some(".codex"), Some("agents"), Some(file), None, 3)
            if file.ends_with(".toml") =>
        {
            path
        }
        (
            "skill",
            Some(".agents" | ".codex" | ".claude"),
            Some("skills"),
            Some(_),
            Some("SKILL.md"),
            4,
        ) => path.parent().ok_or("Invalid skill path.")?,
        _ => return Err("Choose a project-owned skill or Codex agent.".into()),
    };
    let normalized = path.to_str().ok_or("Invalid definition path.")?;
    if kind == "agent" && normalized != definition
        || kind == "skill" && format!("{normalized}/SKILL.md") != definition
    {
        return Err("Choose a normalized project definition path.".into());
    }
    Ok(normalized.to_string())
}

pub(super) fn use_tracked_destinations(root: &Path, sources: &mut [Source]) -> Result<(), String> {
    let (_, manifest) = read_lock(root)?;
    for source in sources {
        let mut paths = manifest["entries"]
            .as_array()
            .expect("validated")
            .iter()
            .filter(|record| forge_owner(record, source.kind) == Some(source.id.as_str()))
            .filter_map(|record| record["destination"].as_str());
        if let Some(path) = paths.next() {
            if paths.next().is_some() {
                return Err(
                    "Use the updater to choose from multiple tracked copies in this project."
                        .into(),
                );
            }
            if destination(source.kind, &definition_path(source.kind, path))? != path {
                return Err("The tracked destination is invalid.".into());
            }
            if source.path != path {
                source.path = path.to_owned();
                source.record_agent_attachment = false;
            }
        }
    }
    Ok(())
}

fn definition_path(kind: &str, destination: &str) -> String {
    if kind == "skill" {
        format!("{destination}/SKILL.md")
    } else {
        destination.to_string()
    }
}

fn master_matches(state: &AppState, data: &Path, kind: &str) -> Result<Vec<MasterMatch>, String> {
    if kind == "agent" {
        Ok(state
            .db
            .list_master_agent_profiles()?
            .into_iter()
            .filter(|item| item.state == "active")
            .map(|item| MasterMatch {
                id: item.id,
                name: item.name,
            })
            .collect())
    } else {
        Ok(master_library::master_skills(data)?
            .into_iter()
            .filter(|item| item.item.valid)
            .map(|item| MasterMatch {
                id: item.master_id,
                name: item.item.name,
            })
            .collect())
    }
}

fn record_at<'a>(manifest: &'a Value, path: &str) -> Result<Option<&'a Value>, String> {
    let records = manifest["entries"].as_array().expect("validated");
    let mut matches = records.iter().filter(|item| {
        item["destination"]
            .as_str()
            .is_some_and(|name| name.eq_ignore_ascii_case(path))
    });
    let first = matches.next();
    if matches.next().is_some() || first.is_some_and(|item| item["destination"] != path) {
        return Err("The source record contains a conflicting path.".into());
    }
    Ok(first)
}

fn forge_owner<'a>(item: &'a Value, kind: &str) -> Option<&'a str> {
    if item["sourceType"] != "forge-master" {
        return None;
    }
    let (owner_kind, id) = item["sourcePath"].as_str()?.split_once(':')?;
    (owner_kind == kind && !id.is_empty()).then_some(id)
}

fn linked_status(actual: Option<&Content>, record: &Value, master: &Content) -> &'static str {
    if actual.is_some_and(|actual| actual.same(master)) {
        let baseline = if matches!(master, Content::Bundle(_)) {
            record["completeFingerprint"]
                .as_str()
                .map(|value| value == master.complete_digest())
        } else {
            record["fingerprint"]
                .as_str()
                .map(|value| value == master.fingerprint())
        };
        return if baseline == Some(true) {
            "current"
        } else {
            "shared-version"
        };
    }
    source_status(
        actual,
        record["fingerprint"].as_str(),
        record["completeFingerprint"].as_str(),
        master,
    )
}

struct ProjectCopies {
    project: Project,
    root: PathBuf,
    manifest: Value,
    files: BTreeMap<String, ProjectSetupFile>,
    needs_recovery: bool,
}

fn inspect_copies(
    project: Project,
    data: &Path,
    kind: &str,
    agent_root: &Path,
    warnings: &mut Vec<String>,
) -> Result<ProjectCopies, String> {
    let root = project_root(&project.workspace_path)?;
    let mut issues = Vec::new();
    let files = project_setup::inspect_updater_definitions(&root, kind, agent_root, &mut issues)
        .into_iter()
        .map(|file| (file.path.clone(), file))
        .collect();
    warnings.extend(
        issues
            .into_iter()
            .map(|issue| format!("{}: {issue}", project.name)),
    );
    let (_, manifest) = read_lock(&root)?;
    let needs_recovery = read_journal(&journal_path(data, &project.id)?)?.is_some();
    Ok(ProjectCopies {
        project,
        root,
        manifest,
        files,
        needs_recovery,
    })
}

fn copy_names(
    project: &ProjectCopies,
    kind: &str,
    masters: &[MasterMatch],
) -> BTreeMap<String, String> {
    let mut names: BTreeMap<String, String> = project
        .files
        .iter()
        .map(|(path, file)| (path.clone(), file.name.clone()))
        .collect();
    for record in project.manifest["entries"].as_array().expect("validated") {
        let Some((owner, path)) = forge_owner(record, kind).zip(record["destination"].as_str())
        else {
            continue;
        };
        let path = definition_path(kind, path);
        let name = masters
            .iter()
            .find(|master| master.id == owner)
            .map(|master| master.name.clone())
            .or_else(|| names.get(&path).cloned())
            .unwrap_or_else(|| path.clone());
        names.insert(path, name);
    }
    names
}

fn describe_copy(
    project: &ProjectCopies,
    kind: &str,
    masters: &[MasterMatch],
    path: String,
    name: String,
    resolve: impl FnOnce(&str) -> Result<Source, String>,
) -> CopyStatus {
    let file = project.files.get(&path);
    let mut copy = CopyStatus {
        project_id: project.project.id.clone(),
        project_name: project.project.name.clone(),
        name,
        path,
        status: "needs-review",
        masters: Vec::new(),
        issue: None,
        can_import: false,
        can_promote: false,
        needs_recovery: project.needs_recovery,
    };
    let result = (|| {
        let destination = destination(kind, &copy.path);
        if file.is_some_and(|file| file.scope != "project") {
            return Err("This definition is a linked file.".into());
        }
        if kind == "agent" && copy.path.starts_with(".claude/agents/") {
            copy.can_import = file.is_some_and(|file| file.valid);
            return Err(
                "This Claude agent can be imported. The updater publishes Codex agents.".into(),
            );
        }
        let destination = destination?;
        let record = record_at(&project.manifest, &destination)?;
        if let Some(record) = record {
            let owner =
                forge_owner(record, kind).ok_or("This path is tracked by another source.")?;
            let master = resolve(owner)?;
            let actual = existing(&project.root, &destination, kind == "skill")?;
            copy.status = linked_status(actual.as_ref(), record, &master.content);
            copy.can_promote = masters.iter().any(|item| item.id == owner);
            copy.masters.push(
                masters
                    .iter()
                    .find(|item| item.id == owner)
                    .cloned()
                    .unwrap_or_else(|| MasterMatch {
                        id: owner.to_string(),
                        name: copy.name.clone(),
                    }),
            );
        } else {
            let source = import_source(&project.root, &project.project.id, kind, &copy.path)?;
            copy.can_import = true;
            copy.masters = masters
                .iter()
                .filter(|master| name_key(&master.name) == name_key(&source.preview.name))
                .cloned()
                .collect();
            copy.status = if copy.masters.is_empty() {
                "independent"
            } else {
                "match"
            };
        }
        Ok(())
    })();
    copy.issue = result.err();
    copy
}

#[tauri::command]
pub(crate) async fn list_forge_updates(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    kind: String,
) -> Result<UpdateInventory, String> {
    validate_kind(&kind)?;
    let mut projects = state.db.list_projects()?;
    let data = app_data(&app)?;
    let agent_root = agent_library::agent_library_root(&data)?;
    let masters = master_matches(&state, &data, &kind)?;
    projects.sort_by_key(|project| {
        (
            project.id != project_id,
            project.name.to_lowercase(),
            project.id.clone(),
        )
    });
    let mut warnings = Vec::new();
    let mut copies = Vec::new();
    let mut focus_names = BTreeSet::new();
    let mut seen_roots = BTreeSet::new();
    for project in projects {
        let focus = project.id == project_id;
        let name = project.name.clone();
        let project = match inspect_copies(project, &data, &kind, &agent_root, &mut warnings) {
            Ok(project) => project,
            Err(error) => {
                warnings.push(format!("{name}: {error}"));
                continue;
            }
        };
        if !seen_roots.insert(project.root.clone()) {
            warnings.push(format!("{name} uses a project folder already shown."));
            continue;
        }
        for (path, name) in copy_names(&project, &kind, &masters) {
            let key = name_key(&name);
            if focus {
                focus_names.insert(key);
            } else if !focus_names.contains(&key) {
                continue;
            }
            copies.push(describe_copy(&project, &kind, &masters, path, name, |id| {
                sources(&app, &state, &data, &kind, id)?
                    .pop()
                    .ok_or_else(|| "The tracked master is unavailable.".to_string())
            }));
        }
    }
    Ok(UpdateInventory {
        copies,
        warnings,
        writable: cfg!(target_os = "macos"),
    })
}

struct Comparison {
    root: PathBuf,
    journal: PathBuf,
    lock_before: Option<Content>,
    manifest: Value,
    path: String,
    master: Source,
    actual: Option<Content>,
    status: &'static str,
    token: String,
}

impl Comparison {
    fn prepare(
        app: &AppHandle,
        state: &AppState,
        data: &Path,
        target: &UpdateTarget,
    ) -> Result<Self, String> {
        Self::prepare_with(
            &state.db,
            data,
            target,
            || {
                sources(app, state, data, &target.kind, &target.master_id)?
                    .pop()
                    .ok_or_else(|| "The master is unavailable.".to_string())
            },
            |name| {
                Ok(master_matches(state, data, &target.kind)?
                    .iter()
                    .any(|item| {
                        item.id == target.master_id && name_key(&item.name) == name_key(name)
                    }))
            },
        )
    }

    fn prepare_with(
        db: &crate::persistence::Database,
        data: &Path,
        target: &UpdateTarget,
        read_master: impl FnOnce() -> Result<Source, String>,
        name_matches: impl FnOnce(&str) -> Result<bool, String>,
    ) -> Result<Self, String> {
        validate_kind(&target.kind)?;
        let project = db.get_project(&target.project_id)?;
        let root = project_root(&project.workspace_path)?;
        let journal = journal_path(data, &target.project_id)?;
        let path = destination(&target.kind, &target.path)?;
        let (lock_before, manifest) = read_lock(&root)?;
        let actual = existing(&root, &path, target.kind == "skill")?;
        let mut master = read_master()?;
        // A link records the actual destination. Never infer a destination from a name.
        master.record_agent_attachment = false;
        let record = record_at(&manifest, &path)?;
        let status = match record {
            Some(record)
                if forge_owner(record, &target.kind) == Some(target.master_id.as_str()) =>
            {
                linked_status(actual.as_ref(), record, &master.content)
            }
            Some(_) => return Err("This path is already tracked by another source.".into()),
            None => {
                let source = import_source(&root, &target.project_id, &target.kind, &target.path)?;
                if !name_matches(&source.preview.name)? {
                    return Err(
                        "The project definition and master no longer have matching names.".into(),
                    );
                }
                "match"
            }
        };
        let token = hash(
            &serde_json::to_vec(&json!([
                target,
                root,
                record,
                master.revision,
                &master.path,
                master.content.complete_digest(),
                actual.as_ref().map(Content::complete_digest)
            ]))
            .map_err(|error| error.to_string())?,
        );
        Ok(Self {
            root,
            journal,
            lock_before,
            manifest,
            path,
            master,
            actual,
            status,
            token,
        })
    }

    fn require_review(&self, token: &str) -> Result<(), String> {
        if self.token != token {
            return Err(
                "The master or project changed after review. Preview the differences again.".into(),
            );
        }
        if read_journal(&self.journal)?.is_some() {
            return Err("Recover or cancel the interrupted publish for this project first.".into());
        }
        Ok(())
    }

    fn lock_write(mut self, mut writes: Vec<WriteEntry>) -> Result<Vec<WriteEntry>, String> {
        let records = self.manifest["entries"].as_array_mut().expect("validated");
        records.retain(|item| item["destination"] != self.path);
        records.push(json!({
            "definitionKind": self.master.kind, "provider": "codex", "destination": self.path,
            "sourceType": "forge-master", "sourceUrl": "", "sourcePath": format!("{}:{}", self.master.kind, self.master.id),
            "version": self.master.revision, "fingerprint": self.master.content.fingerprint(),
            "completeFingerprint": self.master.content.complete_digest(), "license": "", "resolvedCommit": null
        }));
        records.sort_by(|a, b| a["destination"].as_str().cmp(&b["destination"].as_str()));
        let mut bytes =
            serde_json::to_vec_pretty(&self.manifest).map_err(|error| error.to_string())?;
        bytes.push(b'\n');
        writes.push(WriteEntry {
            path: LOCK.into(),
            before: self.lock_before,
            after: Content::File(bytes),
            profile_id: None,
            prior_attachment: None,
        });
        Ok(writes)
    }

    fn commit(
        self,
        db: &crate::persistence::Database,
        data: &Path,
        target: &UpdateTarget,
        publish: bool,
    ) -> Result<(), String> {
        let mut writes = Vec::new();
        if publish {
            writes.push(WriteEntry {
                path: self.path.clone(),
                before: self.actual.clone(),
                after: self.master.content.clone(),
                profile_id: None,
                prior_attachment: None,
            });
        }
        let root = self.root.clone();
        let journal = self.journal.clone();
        commit_writes(
            data,
            &journal,
            &root,
            db,
            &target.project_id,
            self.lock_write(writes)?,
        )
    }
}

fn compare_files(path: &str, master: &Content, project: Option<&Content>) -> Vec<ComparedFile> {
    if matches!(master, Content::File(_)) {
        return vec![ComparedFile {
            path: path.into(),
            status: if project.is_none() {
                "missing"
            } else if project.is_some_and(|copy| copy.same(master)) {
                "current"
            } else {
                "changed"
            },
            master: master.description(),
            project: project.and_then(Content::description),
            master_mode: None,
            project_mode: None,
        }];
    }
    let Content::Bundle(master_files) = master else {
        unreachable!()
    };
    let project_files = match project {
        Some(Content::Bundle(files)) => files.as_slice(),
        _ => &[],
    };
    // Limit inline text per comparison. Every changed file still has a path and status.
    let mut budget = 128 * 1024;
    file_changes(project, master)
        .into_iter()
        .map(|change| {
            let master_file = master_files.iter().find(|file| file.path == change.path);
            let project_file = project_files.iter().find(|file| file.path == change.path);
            let mut preview = |file: Option<&BundleFile>| {
                let file = file?;
                if file.contents.len() > budget || file.contents.len() > 32 * 1024 {
                    return None;
                }
                let result = preview_text(&file.contents)?;
                budget -= file.contents.len();
                Some(result)
            };
            ComparedFile {
                path: change.path,
                status: change.status,
                master: preview(master_file),
                project: preview(project_file),
                master_mode: master_file.map(|file| file.mode),
                project_mode: project_file.map(|file| file.mode),
            }
        })
        .collect()
}

#[tauri::command]
pub(crate) fn preview_forge_update(
    app: AppHandle,
    state: State<'_, AppState>,
    target: UpdateTarget,
) -> Result<UpdatePreview, String> {
    let _master = master_library::lock(&state.db)?;
    let data = app_data(&app)?;
    let item = Comparison::prepare(&app, &state, &data, &target)?;
    let master_path = if target.kind == "skill" {
        master_library::master_skill_path(&state.db, &data, &target.master_id)
            .ok()
            .map(|path| path.join("SKILL.md"))
    } else {
        agent_library::preserved_agent_source(&data, &target.master_id)?
            .map(|source| source.path)
            .or_else(|| {
                agent_library::agent_library_root(&data)
                    .ok()
                    .map(|root| root.join(agent_library::managed_file_name(&target.master_id)))
                    .filter(|path| path.is_file())
            })
    };
    let files = compare_files(&target.path, &item.master.content, item.actual.as_ref());
    Ok(UpdatePreview {
        token: item.token,
        status: item.status,
        master_path: master_path.map_or_else(
            || definition_path(&target.kind, &item.master.path),
            |path| path.to_string_lossy().into_owned(),
        ),
        project_path: item.root.join(&target.path).to_string_lossy().into_owned(),
        files,
    })
}

#[tauri::command]
pub(crate) async fn apply_forge_update(
    app: AppHandle,
    state: State<'_, AppState>,
    target: UpdateTarget,
    token: String,
    action: UpdateAction,
) -> Result<UpdateOutcome, String> {
    if !cfg!(target_os = "macos") {
        return Err("Forge updater writes are currently qualified on macOS.".into());
    }
    let _guard = state.recommendation_mutation_gate.lock().await;
    let _master = master_library::lock(&state.db)?;
    let data = app_data(&app)?;
    let comparison = Comparison::prepare(&app, &state, &data, &target)?;
    comparison.require_review(&token)?;
    let status = comparison.status;
    let warning = match action {
        UpdateAction::Link if status == "match" => {
            comparison.commit(&state.db, &data, &target, false)?;
            None
        }
        UpdateAction::Publish if matches!(status, "update" | "missing") => {
            comparison.commit(&state.db, &data, &target, true)?;
            None
        }
        UpdateAction::Replace if matches!(status, "edited" | "conflict" | "needs-review") => {
            comparison.commit(&state.db, &data, &target, true)?;
            None
        }
        UpdateAction::RecordSharedVersion if status == "shared-version" => {
            comparison.commit(&state.db, &data, &target, false)?;
            None
        }
        UpdateAction::Promote if matches!(status, "edited" | "conflict" | "needs-review") => {
            promote(&app, &state, &data, &target, comparison)?
        }
        _ => return Err("The selected action no longer applies. Refresh the updater.".into()),
    };
    Ok(UpdateOutcome { warning })
}

fn promote(
    app: &AppHandle,
    state: &AppState,
    data: &Path,
    target: &UpdateTarget,
    comparison: Comparison,
) -> Result<Option<String>, String> {
    promote_master(&state.db, data, target, &comparison)?;
    let update_baseline = Comparison::prepare(app, state, data, target).and_then(|updated| {
        if updated.status == "shared-version" {
            updated.commit(&state.db, data, target, false)?;
        } else if updated.status != "current" {
            return Err(
                "The project copy changed during promotion. Review its latest version.".into(),
            );
        }
        Ok(())
    });
    Ok(update_baseline
        .err()
        .map(|error| format!("Master saved. The project tracking record needs attention. {error}")))
}

fn promote_master(
    db: &crate::persistence::Database,
    data: &Path,
    target: &UpdateTarget,
    comparison: &Comparison,
) -> Result<(), String> {
    let incoming = import_source(
        &comparison.root,
        &target.project_id,
        &target.kind,
        &target.path,
    )?;
    match (incoming.agent, incoming.skill) {
        (Some(agent), None) => {
            let bytes = Content::File(agent.contents.as_bytes().to_vec());
            if !comparison
                .actual
                .as_ref()
                .is_some_and(|actual| actual.same(&bytes))
            {
                return Err("The project agent changed after review.".into());
            }
            let file_name = Path::new(&comparison.master.path)
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or("Invalid master agent file name.")?;
            master_library::promote_project_agent(db, data, &target.master_id, file_name, agent)?;
        }
        (None, Some(skill)) => {
            if !comparison
                .actual
                .as_ref()
                .is_some_and(|actual| actual.same(&skill))
            {
                return Err("The project skill changed after review.".into());
            }
            master_library::promote_project_skill(
                db,
                data,
                &target.master_id,
                &comparison.master.content,
                &skill,
                |path| prepare_promoted_bundle(path, &skill),
            )?;
        }
        _ => return Err("The project definition could not be read.".into()),
    }
    Ok(())
}

fn prepare_promoted_bundle(path: &Path, skill: &Content) -> Result<(), String> {
    let Content::Bundle(files) = skill else {
        return Err("Expected a skill bundle.".into());
    };
    for file in files {
        let target = path_in(path, &file.path, true)?;
        // The stage is private. Preserve the permission bits of the reviewed bundle.
        write_file(&target, &file.contents, file.mode)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&target, fs::Permissions::from_mode(file.mode))
                .map_err(|error| error.to_string())?;
        }
    }
    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::{persistence::Database, workspace::WorkspaceStatus};

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!("forge-updater-test-{}", Uuid::new_v4()));
            fs::create_dir(&root).unwrap();
            Self(fs::canonicalize(root).unwrap())
        }

        fn project(&self, db: &Database, name: &str) -> Project {
            let root = self.0.join(name);
            fs::create_dir(&root).unwrap();
            db.upsert_project(&WorkspaceStatus {
                name: name.to_owned(),
                workspace_path: root.to_string_lossy().to_string(),
                workspace_kind: "folder".into(),
                branch: "local".into(),
                is_dirty: false,
            })
            .unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn agent(instructions: &str) -> Vec<u8> {
        format!("name = \"review\"\ndescription = \"Review changes\"\ndeveloper_instructions = \"{instructions}\"\nmodel = \"shared-model\"\n").into_bytes()
    }

    fn write_at(project: &Project, path: &str, contents: &[u8]) {
        let path = Path::new(&project.workspace_path).join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn selective_publish(kind: &str) {
        let fixture = Fixture::new();
        let data = &fixture.0.join("app");
        fs::create_dir(data).unwrap();
        let db = Database::open(&data.join("forge.sqlite3")).unwrap();
        let projects: Vec<_> = ["Source", "Selected", "Unselected", "Independent"]
            .iter()
            .map(|name| fixture.project(&db, name))
            .collect();
        let (master_id, path, edited_path, old, new) = if kind == "agent" {
            let profile = db
                .create_master_agent_profile(
                    "review",
                    "Review changes",
                    "Old instructions",
                    "read-only",
                    8,
                    24_000,
                    1800,
                    50,
                    &Default::default(),
                )
                .unwrap();
            agent_library::preserve_project_agent(
                data,
                &profile.id,
                "codex",
                "review.toml",
                std::str::from_utf8(&agent("Old instructions")).unwrap(),
            )
            .unwrap();
            (
                profile.id,
                ".codex/agents/local-review.toml",
                ".codex/agents/local-review.toml",
                agent("Old instructions"),
                agent("New instructions"),
            )
        } else {
            let definition =
                b"---\nname: review\ndescription: Review changes\n---\n\nRead the script.\n";
            let folder = fixture.0.join("review-bundle");
            fs::create_dir_all(folder.join("scripts")).unwrap();
            fs::write(folder.join("SKILL.md"), definition).unwrap();
            fs::write(folder.join("scripts/review.sh"), b"echo old\n").unwrap();
            let id = import_skill(&db, data, "review", &bundle(&folder).unwrap()).unwrap();
            for project in &projects {
                write_at(project, ".codex/skills/review/SKILL.md", definition);
            }
            (
                id,
                ".codex/skills/review/SKILL.md",
                ".codex/skills/review/scripts/review.sh",
                b"echo old\n".to_vec(),
                b"echo new\n".to_vec(),
            )
        };
        let targets: Vec<_> = projects
            .iter()
            .map(|project| UpdateTarget {
                project_id: project.id.clone(),
                kind: kind.to_owned(),
                master_id: master_id.clone(),
                path: path.into(),
            })
            .collect();
        let inspect = |target: &UpdateTarget| {
            Comparison::prepare_with(
                &db,
                data,
                target,
                || {
                    if kind == "agent" {
                        agent_source(&db.get_agent_profile(&master_id)?, data)
                    } else {
                        let path = master_library::master_skill_path(&db, data, &master_id)?;
                        let content = bundle(&path)?;
                        Ok(Source {
                            kind: "skill",
                            id: master_id.clone(),
                            path: ".agents/skills/review".into(),
                            revision: content.fingerprint(),
                            content,
                            record_agent_attachment: false,
                        })
                    }
                },
                |name| Ok(name == "review"),
            )
            .unwrap()
        };

        for project in &projects {
            write_at(project, edited_path, &old);
        }
        for target in &targets[..3] {
            let reviewed = inspect(target);
            assert_eq!(reviewed.status, "match");
            reviewed.commit(&db, data, target, false).unwrap();
            assert_eq!(inspect(target).status, "current");
        }
        assert_eq!(inspect(&targets[3]).status, "match");
        let stale = inspect(&targets[0]).token;
        write_at(&projects[0], edited_path, &new);
        let edited = inspect(&targets[0]);
        assert_eq!(edited.status, "edited");
        assert!(
            edited
                .require_review(&stale)
                .unwrap_err()
                .contains("changed after review")
        );
        let files = compare_files(path, &edited.master.content, edited.actual.as_ref());
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].status, "changed");
        if kind == "skill" {
            assert_eq!(files[0].path, "scripts/review.sh");
        }
        promote_master(&db, data, &targets[0], &edited).unwrap();
        assert!(
            db.master_revisions(kind, &master_id)
                .unwrap()
                .iter()
                .any(|entry| entry.action == "promoted")
        );
        let source = inspect(&targets[0]);
        assert_eq!(source.status, "shared-version");
        source.commit(&db, data, &targets[0], false).unwrap();
        assert_eq!(inspect(&targets[0]).status, "current");

        let selected = inspect(&targets[1]);
        assert_eq!(selected.status, "update");
        selected.require_review(&selected.token).unwrap();
        let pending = Journal {
            id: Uuid::new_v4(),
            root: selected.root.clone(),
            entries: vec![],
        };
        fs::write(&selected.journal, serde_json::to_vec(&pending).unwrap()).unwrap();
        assert!(
            selected
                .require_review(&selected.token)
                .unwrap_err()
                .contains("interrupted")
        );
        fs::remove_file(&selected.journal).unwrap();
        selected.commit(&db, data, &targets[1], true).unwrap();
        assert_eq!(inspect(&targets[1]).status, "current");
        assert_eq!(inspect(&targets[2]).status, "update");
        assert_eq!(inspect(&targets[3]).status, "match");
        for (index, project) in projects.iter().enumerate() {
            let expected = if index < 2 { &new } else { &old };
            assert_eq!(
                fs::read(Path::new(&project.workspace_path).join(edited_path)).unwrap(),
                *expected
            );
        }
        let competing = if kind == "agent" {
            agent("Competing instructions")
        } else {
            b"echo competing\n".to_vec()
        };
        write_at(&projects[2], edited_path, &competing);
        assert_eq!(inspect(&targets[2]).status, "conflict");
        let mut sources = vec![inspect(&targets[1]).master];
        use_tracked_destinations(Path::new(&projects[1].workspace_path), &mut sources).unwrap();
        assert_eq!(sources[0].path, destination(kind, path).unwrap());
        let absent = fixture.project(&db, "Unavailable");
        fs::remove_dir(&absent.workspace_path).unwrap();
        assert!(inspect_copies(absent, data, kind, data, &mut Vec::new()).is_err());
    }

    #[test]
    fn promotes_agent_and_publishes_to_only_the_selected_registered_copy() {
        selective_publish("agent");
    }

    #[test]
    fn promotes_skill_script_and_publishes_to_only_the_selected_registered_copy() {
        selective_publish("skill");
    }
}
