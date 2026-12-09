use std::{
    collections::HashSet,
    fs,
    path::{Component, Path, PathBuf},
    sync::MutexGuard,
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::{
    AppState, agent_library, agent_profiles, bundled_skills,
    core::{
        AgentExecutionTarget, AgentGroup, AgentGroupDraft, AgentGroupDraftAgent, AgentProfile,
        LibraryDefinitionMutationResult, LibraryItem, SkillCatalogEntry,
    },
    persistence::Database,
    skill_library,
};

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum MasterKind {
    Agent,
    Skill,
    Team,
}

impl MasterKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Agent => "agent",
            Self::Skill => "skill",
            Self::Team => "team",
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MasterRevision {
    pub(crate) id: String,
    pub(crate) created_at: String,
    pub(crate) action: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MasterLibrary {
    agents: Vec<AgentProfile>,
    skills: Vec<MasterSkill>,
    teams: Vec<AgentGroup>,
    team_skill_catalog: Vec<SkillCatalogEntry>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MasterSkill {
    pub(crate) master_id: String,
    #[serde(flatten)]
    pub(crate) item: LibraryItem,
}

#[derive(Serialize)]
pub(crate) struct MasterSkillContents {
    contents: String,
    fingerprint: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MasterAgentDraft {
    name: String,
    description: String,
    instructions: String,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct PreservedAgent {
    provider: String,
    file_name: String,
    contents: String,
}

#[derive(Serialize, Deserialize)]
struct AgentSnapshot {
    profile: AgentProfile,
    preserved: Option<PreservedAgent>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
struct SkillFile {
    path: String,
    contents: String,
    #[serde(default)]
    mode: Option<u32>,
}

#[derive(Serialize, Deserialize, PartialEq, Eq)]
struct SkillSnapshot {
    fingerprint: String,
    files: Vec<SkillFile>,
    directories: Vec<String>,
}

#[tauri::command]
pub(crate) fn list_master_library(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<MasterLibrary, String> {
    let _mutation = lock(&state.db)?;
    let skills = master_skills(&app_data(&app)?)?;
    Ok(MasterLibrary {
        agents: state.db.list_master_agent_profiles()?,
        teams: state.db.list_agent_groups(false)?,
        team_skill_catalog: team_catalog(&app, &skills)?,
        skills,
    })
}

#[tauri::command]
pub(crate) fn get_master_skill(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<MasterSkillContents, String> {
    let _mutation = lock(&state.db)?;
    let path = master_skill_path(&state.db, &app_data(&app)?, &id)?;
    let (fingerprint, _, _) = skill_library::skill_bundle_fingerprint(&path)?;
    let contents = fs::read_to_string(path.join("SKILL.md")).map_err(file_error)?;
    require_version(
        &fingerprint,
        &skill_library::skill_bundle_fingerprint(&path)?.0,
    )?;
    Ok(MasterSkillContents {
        contents,
        fingerprint,
    })
}

#[tauri::command]
pub(crate) fn save_master_agent(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Option<String>,
    expected_revision: Option<i64>,
    draft: MasterAgentDraft,
) -> Result<AgentProfile, String> {
    let _mutation = lock(&state.db)?;
    let app_data = app_data(&app)?;
    if let Some(id) = id {
        let previous = agent_snapshot(&state.db, &app_data, &id)?;
        require_revision(expected_revision, previous.profile.revision)?;
        let mut edited = previous.profile.clone();
        edited.name = draft.name;
        edited.description = draft.description;
        edited.instructions = draft.instructions;
        update_agent(&state.db, &app_data, &previous, &edited, None, "saved")
    } else {
        agent_profiles::validate_identity(&draft.name, &draft.description, &draft.instructions)?;
        let defaults = agent_profiles::default_for_role(agent_profiles::ARCHITECT)
            .ok_or_else(|| "Default agent settings are unavailable.".to_string())?;
        let profile = state.db.create_master_agent_profile(
            &draft.name,
            &draft.description,
            &draft.instructions,
            defaults.sandbox_mode,
            defaults.context_file_limit,
            defaults.context_token_budget,
            defaults.run_seconds,
            defaults.tool_call_limit,
            &AgentExecutionTarget::default(),
        )?;
        finish_new_agent(&state.db, &app_data, &profile, None, "created")?;
        Ok(profile)
    }
}

#[tauri::command]
pub(crate) fn save_master_skill(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Option<String>,
    expected_fingerprint: Option<String>,
    name: String,
    contents: String,
) -> Result<String, String> {
    let _mutation = lock(&state.db)?;
    save_skill(
        &state.db,
        &app_data(&app)?,
        id.as_deref(),
        expected_fingerprint.as_deref(),
        &name,
        &contents,
    )
}

#[tauri::command]
pub(crate) fn save_master_team(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Option<String>,
    expected_revision: Option<i64>,
    draft: AgentGroupDraft,
) -> Result<AgentGroup, String> {
    let _mutation = lock(&state.db)?;
    let app_data = app_data(&app)?;
    crate::validate_group_skills(&team_catalog(&app, &master_skills(&app_data)?)?, &draft)?;
    if let Some(id) = id {
        let previous = state.db.get_agent_group(&id)?;
        require_revision(expected_revision, previous.revision)?;
        update_team(&state.db, &previous, &draft, "saved")
    } else {
        create_team(&state.db, &draft, "created")
    }
}

#[tauri::command]
pub(crate) fn duplicate_master_item(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: MasterKind,
    id: String,
) -> Result<String, String> {
    let _mutation = lock(&state.db)?;
    let app_data = app_data(&app)?;
    match kind {
        MasterKind::Agent => duplicate_agent(&state.db, &app_data, &id),
        MasterKind::Skill => duplicate_skill(&state.db, &app_data, &id),
        MasterKind::Team => {
            let previous = state.db.get_agent_group(&id)?;
            let mut draft = team_draft(&previous);
            draft.name = copy_name(&draft.name, 1, 80);
            Ok(create_team(&state.db, &draft, "duplicated")?.id)
        }
    }
}

#[tauri::command]
pub(crate) fn list_master_revisions(
    state: State<'_, AppState>,
    kind: MasterKind,
    id: String,
) -> Result<Vec<MasterRevision>, String> {
    let _mutation = lock(&state.db)?;
    state.db.master_revisions(kind.as_str(), &id)
}

#[derive(Serialize)]
pub(crate) struct RevisionPreview {
    title: String,
    summary: String,
    contents: String,
    files: Vec<String>,
}

#[tauri::command]
pub(crate) fn read_master_revision(
    state: State<'_, AppState>,
    kind: MasterKind,
    id: String,
    revision_id: String,
) -> Result<RevisionPreview, String> {
    let _mutation = lock(&state.db)?;
    let snapshot = state
        .db
        .master_revision_snapshot(kind.as_str(), &id, &revision_id)?;
    match kind {
        MasterKind::Agent => {
            let saved: AgentSnapshot = serde_json::from_str(&snapshot).map_err(json_error)?;
            let profile = saved.profile;
            let target = profile.default_execution_target;
            Ok(RevisionPreview {
                title: profile.name,
                summary: format!(
                    "{} · {} · {}",
                    profile.description,
                    target.model_id.as_deref().unwrap_or("Host model"),
                    target
                        .reasoning_effort
                        .as_deref()
                        .unwrap_or("Host reasoning")
                ),
                contents: profile.instructions,
                files: saved
                    .preserved
                    .into_iter()
                    .map(|file| file.file_name)
                    .collect(),
            })
        }
        MasterKind::Skill => {
            let saved: SkillSnapshot = serde_json::from_str(&snapshot).map_err(json_error)?;
            let mut files = decode_skill_files(&saved)?;
            let index = files
                .iter()
                .position(|(path, _)| path == "SKILL.md")
                .ok_or("The skill version is missing its instructions.")?;
            let (_, contents) = files.swap_remove(index);
            Ok(RevisionPreview {
                title: "Skill instructions".into(),
                summary: format!("{} saved files", saved.files.len()),
                contents: String::from_utf8(contents).map_err(|e| e.to_string())?,
                files: saved.files.into_iter().map(|file| file.path).collect(),
            })
        }
        MasterKind::Team => {
            let team: AgentGroup = serde_json::from_str(&snapshot).map_err(json_error)?;
            let members = team.agents.iter().map(|member| {
                format!(
                    "{}{}",
                    member.name,
                    if member.is_default { " (lead)" } else { "" }
                )
            });
            let skills = team
                .skills
                .iter()
                .map(|skill| format!("Skill: {}", skill.name));
            Ok(RevisionPreview {
                title: team.name,
                summary: team.description,
                contents: members.chain(skills).collect::<Vec<_>>().join("\n"),
                files: Vec::new(),
            })
        }
    }
}

#[tauri::command]
pub(crate) fn restore_master_revision(
    app: AppHandle,
    state: State<'_, AppState>,
    kind: MasterKind,
    id: String,
    revision_id: String,
    expected_version: String,
) -> Result<(), String> {
    let _mutation = lock(&state.db)?;
    let app_data = app_data(&app)?;
    let snapshot = state
        .db
        .master_revision_snapshot(kind.as_str(), &id, &revision_id)?;
    match kind {
        MasterKind::Agent => {
            let current = agent_snapshot(&state.db, &app_data, &id)?;
            let restored: AgentSnapshot = serde_json::from_str(&snapshot).map_err(json_error)?;
            require_version(&expected_version, &current.profile.revision.to_string())?;
            update_agent(
                &state.db,
                &app_data,
                &current,
                &restored.profile,
                Some(restored.preserved.as_ref()),
                "restored",
            )?;
        }
        MasterKind::Skill => {
            restore_skill(&state.db, &app_data, &id, &expected_version, &snapshot)?
        }
        MasterKind::Team => {
            let current = state.db.get_agent_group(&id)?;
            let restored: AgentGroup = serde_json::from_str(&snapshot).map_err(json_error)?;
            require_version(&expected_version, &current.revision.to_string())?;
            let draft = team_draft(&restored);
            crate::validate_group_skills(&team_catalog(&app, &master_skills(&app_data)?)?, &draft)?;
            update_team(&state.db, &current, &draft, "restored")?;
        }
    }
    Ok(())
}

fn app_data(app: &AppHandle) -> Result<PathBuf, String> {
    crate::native_paths::app_data_dir(app)
        .map_err(|error| format!("Could not find the local app-data folder: {error}"))
}

pub(crate) fn lock(db: &Database) -> Result<MutexGuard<'_, ()>, String> {
    db.master_library_gate
        .lock()
        .map_err(|_| "The master library is unavailable.".to_string())
}

fn require_revision(expected: Option<i64>, actual: i64) -> Result<(), String> {
    require_version(
        &expected.map(|value| value.to_string()).unwrap_or_default(),
        &actual.to_string(),
    )
}

fn require_version(expected: &str, actual: &str) -> Result<(), String> {
    if expected == actual {
        Ok(())
    } else {
        Err("This master item changed after review. Reload it before continuing.".into())
    }
}

fn file_error(error: std::io::Error) -> String {
    format!("Could not update or read the master library files: {error}")
}

fn json_error(error: serde_json::Error) -> String {
    format!("Could not encode or decode the library revision: {error}")
}

fn managed_root(app_data: &Path) -> Result<PathBuf, String> {
    let root = skill_library::managed_global_root(app_data)?;
    let canonical_app_data = fs::canonicalize(app_data).map_err(file_error)?;
    if root.parent() != Some(canonical_app_data.as_path()) {
        return Err("The master skill library resolves outside the active profile.".into());
    }
    Ok(root)
}

fn checked_relative(relative: &Path) -> Result<(), String> {
    if relative.as_os_str().is_empty()
        || relative.to_string_lossy().contains(':')
        || (cfg!(unix) && relative.to_string_lossy().contains('\\'))
        || relative
            .components()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err("The master skill path is invalid.".into());
    }
    Ok(())
}

pub(crate) fn master_skill_id(app_data: &Path, source_path: &Path) -> Result<String, String> {
    let root = managed_root(app_data)?;
    source_skill_id(&root, source_path)
}

fn source_skill_id(root: &Path, source: &Path) -> Result<String, String> {
    let source = if source.file_name().is_some_and(|name| name == "SKILL.md") {
        source
            .parent()
            .ok_or_else(|| "The skill has no bundle folder.".to_string())?
    } else {
        source
    };
    let relative = source
        .strip_prefix(root)
        .map_err(|_| "The skill is outside the active master library.".to_string())?;
    checked_relative(relative)?;
    if relative.components().any(|part| {
        part.as_os_str()
            .to_string_lossy()
            .starts_with(".cnerd-master-")
    }) {
        return Err("Temporary master library folders are unavailable.".into());
    }
    let text = relative
        .to_str()
        .ok_or_else(|| "This master skill path is not valid UTF-8.".to_string())?;
    if let Some(name) = relative
        .strip_prefix(".agents/skills")
        .ok()
        .filter(|value| value.components().count() == 1)
        .and_then(Path::to_str)
        .filter(|value| !value.contains(':'))
    {
        return Ok(format!("managed:{name}"));
    }
    Ok(format!("managed-path:{}", URL_SAFE_NO_PAD.encode(text)))
}

pub(crate) fn master_skill_path(
    _db: &Database,
    app_data: &Path,
    id: &str,
) -> Result<PathBuf, String> {
    let root = managed_root(app_data)?;
    let relative = if let Some(name) = id.strip_prefix("managed:") {
        if Path::new(name).components().count() != 1 || name.contains(':') {
            return Err("The master skill ID is invalid.".into());
        }
        checked_relative(Path::new(name))?;
        Path::new(".agents/skills").join(name)
    } else if let Some(encoded) = id.strip_prefix("managed-path:") {
        let bytes = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|_| "The master skill ID is invalid.".to_string())?;
        PathBuf::from(
            String::from_utf8(bytes).map_err(|_| "The master skill ID is invalid.".to_string())?,
        )
    } else {
        return Err("Choose a master skill from the active profile.".into());
    };
    checked_relative(&relative)?;
    let path = root.join(relative);
    if source_skill_id(&root, &path)? != id || fs::canonicalize(&path).map_err(file_error)? != path
    {
        return Err("The master skill resolves outside its managed folder.".into());
    }
    if !fs::symlink_metadata(path.join("SKILL.md"))
        .map_err(file_error)?
        .file_type()
        .is_file()
    {
        return Err("A master skill must contain a regular SKILL.md file.".into());
    }
    Ok(path)
}

pub(crate) fn master_skills(app_data: &Path) -> Result<Vec<MasterSkill>, String> {
    let Some(root) = skill_library::existing_managed_global_root(app_data)? else {
        return Ok(Vec::new());
    };
    let canonical_app_data = fs::canonicalize(app_data).map_err(file_error)?;
    if root.parent() != Some(canonical_app_data.as_path()) {
        return Err("The master skill library resolves outside the active profile.".into());
    }
    let inventory = skill_library::scan_managed_library(&root)?;
    let mut results = Vec::new();
    for item in inventory
        .items
        .into_iter()
        .filter(|item| item.kind == "skill")
    {
        for location in &item.source_locations {
            let path = Path::new(&location.path);
            let Ok(id) = source_skill_id(&root, path) else {
                continue;
            };
            if fs::canonicalize(path).ok().as_deref() != Some(path) {
                continue;
            }
            let mut entry = item.clone();
            entry.source_path.clone_from(&location.path);
            results.push(MasterSkill {
                master_id: id,
                item: entry,
            });
        }
    }
    Ok(results)
}

fn team_catalog(app: &AppHandle, skills: &[MasterSkill]) -> Result<Vec<SkillCatalogEntry>, String> {
    let mut catalog = bundled_skills::skill_catalog(app)?;
    add_managed_team_skills(&mut catalog, skills);
    Ok(catalog)
}

pub(crate) fn add_managed_team_skills(
    catalog: &mut Vec<SkillCatalogEntry>,
    skills: &[MasterSkill],
) {
    let mut registered = catalog
        .iter()
        .map(|entry| entry.id.clone())
        .collect::<HashSet<_>>();
    let mut managed = skills
        .iter()
        .filter(|skill| skill.item.valid)
        .collect::<Vec<_>>();
    managed.sort_by_key(|skill| !skill.master_id.starts_with("managed:"));
    for skill in managed {
        let item = &skill.item;
        let name = Path::new(&item.source_path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(&item.name);
        let id = format!("managed:{name}");
        if registered.insert(id.clone()) {
            catalog.push(SkillCatalogEntry {
                id,
                name: name.to_string(),
                display_name: item.name.clone(),
                description: item.description.clone(),
                source_kind: "managed".into(),
                source_path: item.source_path.clone(),
                fingerprint: item.fingerprint.clone(),
                version: "managed".into(),
                core: false,
                state: "active".into(),
            });
        }
    }
}

fn record<T: Serialize>(
    db: &Database,
    kind: MasterKind,
    id: &str,
    version: &str,
    action: &str,
    snapshot: &T,
) -> Result<(), String> {
    db.save_master_revision(
        kind.as_str(),
        id,
        version,
        action,
        &serde_json::to_string(snapshot).map_err(json_error)?,
    )
}

pub(crate) fn register_master_revision(
    db: &Database,
    app_data: &Path,
    kind: MasterKind,
    id: &str,
    action: &str,
) -> Result<(), String> {
    match kind {
        MasterKind::Agent => record_agent(db, &agent_snapshot(db, app_data, id)?, action),
        MasterKind::Skill => {
            let snapshot = skill_snapshot(&master_skill_path(db, app_data, id)?)?;
            record_skill(db, id, &snapshot, action)
        }
        MasterKind::Team => record_team(db, &db.get_agent_group(id)?, action),
    }
}

fn master_agent(db: &Database, id: &str) -> Result<AgentProfile, String> {
    db.list_master_agent_profiles()?
        .into_iter()
        .find(|agent| agent.id == id)
        .ok_or_else(|| "This agent is no longer in the profile's master library.".into())
}

fn agent_snapshot(db: &Database, app_data: &Path, id: &str) -> Result<AgentSnapshot, String> {
    let profile = master_agent(db, id)?;
    let preserved = agent_library::preserved_agent_source(app_data, id)?
        .map(|source| {
            Ok::<_, String>(PreservedAgent {
                contents: fs::read_to_string(&source.path).map_err(file_error)?,
                file_name: source.file_name,
                provider: source.provider,
            })
        })
        .transpose()?;
    Ok(AgentSnapshot { profile, preserved })
}

fn record_agent(db: &Database, snapshot: &AgentSnapshot, action: &str) -> Result<(), String> {
    let profile = &snapshot.profile;
    record(
        db,
        MasterKind::Agent,
        &profile.id,
        &profile.revision.to_string(),
        action,
        snapshot,
    )
}

fn install_agent_source(
    app_data: &Path,
    profile: &AgentProfile,
    source: Option<&PreservedAgent>,
) -> Result<(), String> {
    agent_library::write_managed_agent(app_data, profile)?;
    match source {
        Some(source) => {
            agent_library::replace_preserved_agent_source(
                app_data,
                &profile.id,
                &source.provider,
                &source.file_name,
                &source.contents,
            )?;
        }
        None => agent_library::remove_preserved_agent(app_data, &profile.id)?,
    }
    Ok(())
}

fn update_agent_values(
    db: &Database,
    edited: &AgentProfile,
    expected: i64,
) -> Result<AgentProfile, String> {
    db.update_agent_profile_checked(
        &edited.id,
        Some(expected),
        &edited.name,
        &edited.description,
        &edited.instructions,
        "",
        &edited.sandbox_mode,
        edited.context_file_limit,
        edited.context_token_budget,
        edited.run_seconds,
        edited.tool_call_limit,
        &edited.default_execution_target,
    )
}

fn update_agent(
    db: &Database,
    app_data: &Path,
    previous: &AgentSnapshot,
    edited: &AgentProfile,
    restore_source: Option<Option<&PreservedAgent>>,
    action: &str,
) -> Result<AgentProfile, String> {
    if previous.profile.id != edited.id {
        return Err("The revision belongs to a different master agent.".into());
    }
    record_agent(db, previous, "previous")?;
    let updated = update_agent_values(db, edited, previous.profile.revision)?;
    let outcome = (|| {
        if let Some(source) = restore_source {
            install_agent_source(app_data, &updated, source)?;
        } else {
            crate::sync_library_agent_files(app_data, &updated)?;
        }
        register_master_revision(db, app_data, MasterKind::Agent, &updated.id, action)
    })();
    if let Err(error) = outcome {
        let rollback =
            update_agent_values(db, &previous.profile, updated.revision).and_then(|profile| {
                install_agent_source(app_data, &profile, previous.preserved.as_ref())
            });
        return Err(recovery_error(error, rollback));
    }
    master_agent(db, &updated.id)
}

pub(crate) fn promote_project_agent(
    db: &Database,
    data: &Path,
    id: &str,
    file_name: &str,
    source: crate::project_setup::ProjectAgentSource,
) -> Result<(), String> {
    let previous = agent_snapshot(db, data, id)?;
    if previous.profile.state != "active" || !previous.profile.project_id.is_empty() {
        return Err("Choose an active Forge library master.".into());
    }
    let mut edited = previous.profile.clone();
    edited.name = source.name;
    edited.description = source.description;
    edited.instructions = source.instructions;
    edited.sandbox_mode = source.sandbox_mode;
    let preserved = PreservedAgent {
        provider: source.provider,
        file_name: file_name.to_owned(),
        contents: source.contents,
    };
    update_agent(
        db,
        data,
        &previous,
        &edited,
        Some(Some(&preserved)),
        "promoted",
    )?;
    Ok(())
}

pub(crate) fn set_master_agent_execution_target(
    db: &Database,
    app_data: &Path,
    id: &str,
    target: AgentExecutionTarget,
) -> Result<AgentProfile, String> {
    let previous = agent_snapshot(db, app_data, id)?;
    let mut edited = previous.profile.clone();
    edited.default_execution_target = target;
    update_agent(
        db,
        app_data,
        &previous,
        &edited,
        Some(previous.preserved.as_ref()),
        "saved",
    )?;
    db.get_agent_profile(id)
}

fn finish_new_agent(
    db: &Database,
    app_data: &Path,
    profile: &AgentProfile,
    source: Option<&PreservedAgent>,
    action: &str,
) -> Result<(), String> {
    let outcome = (|| {
        install_agent_source(app_data, profile, source)?;
        if source.is_some() {
            agent_library::update_preserved_agent_source(app_data, profile)?;
        }
        register_master_revision(db, app_data, MasterKind::Agent, &profile.id, action)
    })();
    if let Err(error) = outcome {
        let rollback = db
            .delete_agent_profile(&profile.id)
            .and_then(|()| agent_library::remove_preserved_agent(app_data, &profile.id))
            .and_then(|()| agent_library::remove_managed_agent(app_data, &profile.id));
        return Err(recovery_error(error, rollback));
    }
    Ok(())
}

fn duplicate_agent(db: &Database, app_data: &Path, id: &str) -> Result<String, String> {
    let source = agent_snapshot(db, app_data, id)?;
    let profile = &source.profile;
    let names = db
        .list_master_agent_profiles()?
        .into_iter()
        .map(|profile| profile.name.to_lowercase())
        .collect::<HashSet<_>>();
    let (number, name) = (1..=1_000)
        .map(|number| (number, copy_name(&profile.name, number, 80)))
        .find(|(_, name)| !names.contains(&name.to_lowercase()))
        .ok_or_else(|| "Choose a different name before duplicating this agent.".to_string())?;
    let preserved = source.preserved.map(|mut source| {
        let file_name = Path::new(&source.file_name);
        let stem = file_name
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("agent");
        let extension = file_name
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or("toml");
        let mut stem_end = stem.len().min(160);
        while !stem.is_char_boundary(stem_end) {
            stem_end -= 1;
        }
        source.file_name = format!("{}-copy-{number}.{extension}", &stem[..stem_end]);
        source
    });
    let duplicate = db.create_master_agent_profile(
        &name,
        &profile.description,
        &profile.instructions,
        &profile.sandbox_mode,
        profile.context_file_limit,
        profile.context_token_budget,
        profile.run_seconds,
        profile.tool_call_limit,
        &profile.default_execution_target,
    )?;
    finish_new_agent(db, app_data, &duplicate, preserved.as_ref(), "duplicated")?;
    Ok(duplicate.id)
}

fn copy_name(name: &str, number: usize, limit: usize) -> String {
    let suffix = if number == 1 {
        " Copy".to_string()
    } else {
        format!(" Copy {number}")
    };
    let base = name.chars().take(limit - suffix.len()).collect::<String>();
    format!("{}{suffix}", base.trim_end())
}

pub(crate) fn record_team(db: &Database, team: &AgentGroup, action: &str) -> Result<(), String> {
    record(
        db,
        MasterKind::Team,
        &team.id,
        &team.revision.to_string(),
        action,
        team,
    )
}

fn team_draft(team: &AgentGroup) -> AgentGroupDraft {
    AgentGroupDraft {
        name: team.name.clone(),
        description: team.description.clone(),
        category: team.category.clone(),
        pack_version: team.pack_version.clone(),
        agents: team
            .agents
            .iter()
            .map(|agent| AgentGroupDraftAgent {
                source_kind: agent.source_kind.clone(),
                source_id: agent.source_id.clone(),
                is_default: agent.is_default,
            })
            .collect(),
        skill_ids: team
            .skills
            .iter()
            .map(|skill| skill.skill_id.clone())
            .collect(),
    }
}

pub(crate) fn create_team(
    db: &Database,
    draft: &AgentGroupDraft,
    action: &str,
) -> Result<AgentGroup, String> {
    let team = db.create_agent_group(draft)?;
    if let Err(error) = record_team(db, &team, action) {
        return Err(recovery_error(error, db.delete_agent_group(&team.id)));
    }
    Ok(team)
}

pub(crate) fn update_team(
    db: &Database,
    previous: &AgentGroup,
    draft: &AgentGroupDraft,
    action: &str,
) -> Result<AgentGroup, String> {
    if previous.kind == "builtin" {
        return Err("Duplicate this built-in team before editing it.".into());
    }
    record_team(db, previous, "previous")?;
    let edited = db.update_agent_group(&previous.id, previous.revision, draft)?;
    if let Err(error) = record_team(db, &edited, action) {
        let rollback = db
            .update_agent_group(&previous.id, edited.revision, &team_draft(previous))
            .map(|_| ());
        return Err(recovery_error(error, rollback));
    }
    Ok(edited)
}

fn recovery_error(error: String, rollback: Result<(), String>) -> String {
    match rollback {
        Ok(()) => error,
        Err(rollback) => format!("{error} Recovery also failed: {rollback}"),
    }
}

fn skill_snapshot(path: &Path) -> Result<SkillSnapshot, String> {
    let (fingerprint, _, _) = skill_library::skill_bundle_fingerprint(path)?;
    let mut files = Vec::new();
    let mut directories = Vec::new();
    let mut pending = vec![path.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).map_err(file_error)? {
            let entry = entry.map_err(file_error)?;
            let entry_path = entry.path();
            let relative = entry_path
                .strip_prefix(path)
                .map_err(|_| "The skill bundle path is invalid.".to_string())?;
            checked_relative(relative)?;
            let relative = relative.to_str().ok_or_else(|| {
                "The skill bundle contains a filename that is not valid UTF-8.".to_string()
            })?;
            let relative = relative.replace(std::path::MAIN_SEPARATOR, "/");
            let metadata = fs::symlink_metadata(&entry_path).map_err(file_error)?;
            if metadata.is_dir() {
                directories.push(relative);
                pending.push(entry_path);
            } else if metadata.is_file() {
                #[cfg(unix)]
                let mode = {
                    use std::os::unix::fs::PermissionsExt;
                    Some(metadata.permissions().mode() & 0o777)
                };
                #[cfg(not(unix))]
                let mode = None;
                files.push(SkillFile {
                    path: relative,
                    contents: URL_SAFE_NO_PAD.encode(fs::read(&entry_path).map_err(file_error)?),
                    mode,
                });
            } else {
                return Err(
                    "A master skill bundle must contain regular files and directories.".into(),
                );
            }
        }
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    directories.sort();
    require_version(
        &fingerprint,
        &skill_library::skill_bundle_fingerprint(path)?.0,
    )?;
    let snapshot = SkillSnapshot {
        fingerprint,
        files,
        directories,
    };
    verify_skill_snapshot(&snapshot)?;
    Ok(snapshot)
}

fn decode_skill_files(snapshot: &SkillSnapshot) -> Result<Vec<(String, Vec<u8>)>, String> {
    snapshot
        .files
        .iter()
        .map(|file| {
            checked_relative(Path::new(&file.path))?;
            URL_SAFE_NO_PAD
                .decode(&file.contents)
                .map(|bytes| (file.path.clone(), bytes))
                .map_err(|_| "The skill revision contains an invalid file.".to_string())
        })
        .collect()
}

fn verify_skill_snapshot(snapshot: &SkillSnapshot) -> Result<(), String> {
    let mut files = decode_skill_files(snapshot)?;
    require_version(
        &snapshot.fingerprint,
        &skill_library::fingerprint_directory_bundle(&mut files),
    )
}

fn write_skill_snapshot(path: &Path, snapshot: &SkillSnapshot) -> Result<(), String> {
    let decoded = decode_skill_files(snapshot)?;
    verify_skill_snapshot(snapshot)?;
    if !decoded.iter().any(|(relative, _)| relative == "SKILL.md") {
        return Err("The skill revision is missing SKILL.md.".into());
    }
    for relative in &snapshot.directories {
        checked_relative(Path::new(relative))?;
        fs::create_dir_all(path.join(relative)).map_err(file_error)?;
    }
    for (file, (relative, contents)) in snapshot.files.iter().zip(decoded) {
        let target = path.join(relative);
        fs::write(&target, contents).map_err(file_error)?;
        #[cfg(unix)]
        if let Some(mode) = file.mode {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&target, fs::Permissions::from_mode(mode & 0o777))
                .map_err(file_error)?;
        }
        #[cfg(not(unix))]
        let _ = file;
    }
    Ok(())
}

fn record_skill(
    db: &Database,
    id: &str,
    snapshot: &SkillSnapshot,
    action: &str,
) -> Result<(), String> {
    let payload = serde_json::to_string(snapshot).map_err(json_error)?;
    let version = format!("{:x}", Sha256::digest(payload.as_bytes()));
    db.save_master_revision(MasterKind::Skill.as_str(), id, &version, action, &payload)
}

fn save_skill(
    db: &Database,
    app_data: &Path,
    id: Option<&str>,
    expected: Option<&str>,
    name: &str,
    contents: &str,
) -> Result<String, String> {
    if let Some(id) = id {
        let path = master_skill_path(db, app_data, id)?;
        let previous = skill_snapshot(&path)?;
        require_version(expected.unwrap_or_default(), &previous.fingerprint)?;
        skill_library::validate_managed_definition_draft(
            app_data,
            "skill",
            &path.to_string_lossy(),
            &previous.fingerprint,
            contents,
        )?;
        record_skill(db, id, &previous, "previous")?;
        replace_skill_bundle(
            &path,
            &previous,
            |stage| {
                write_skill_snapshot(stage, &previous)?;
                fs::write(stage.join("SKILL.md"), contents).map_err(file_error)
            },
            |updated| record_skill(db, id, updated, "saved"),
        )?;
        Ok(id.to_string())
    } else {
        let root = managed_root(app_data)?;
        verify_skill_parent(&root)?;
        let result =
            skill_library::create_managed_skill(app_data, "", name.trim(), contents, false)?;
        let id = result.catalog_id;
        let bundle = Path::new(&result.library_path)
            .parent()
            .ok_or_else(|| "The new skill has no bundle directory.".to_string())?;
        finish_new_skill(db, &id, bundle, "created")?;
        Ok(id)
    }
}

pub(crate) fn save_advanced_skill(
    db: &Database,
    app_data: &Path,
    source_path: &str,
    expected_fingerprint: &str,
    contents: &str,
) -> Result<LibraryDefinitionMutationResult, String> {
    let id = master_skill_id(app_data, Path::new(source_path))?;
    let bundle = master_skill_path(db, app_data, &id)?;
    let previous = skill_snapshot(&bundle)?;
    require_version(expected_fingerprint, &previous.fingerprint)?;
    record_skill(db, &id, &previous, "previous")?;
    let result = skill_library::save_managed_definition(
        app_data,
        "skill",
        source_path,
        expected_fingerprint,
        contents,
    )?;
    let updated = skill_snapshot(&bundle)?;
    require_version(&result.fingerprint, &updated.fingerprint)?;
    if let Err(error) = record_skill(db, &id, &updated, "saved") {
        let rollback = replace_skill_bundle(
            &bundle,
            &updated,
            |stage| write_skill_snapshot(stage, &previous),
            |_| Ok(()),
        );
        return Err(recovery_error(error, rollback));
    }
    Ok(result)
}

fn verify_skill_parent(root: &Path) -> Result<(), String> {
    for parent in [root.join(".agents"), root.join(".agents/skills")] {
        match fs::symlink_metadata(&parent) {
            Ok(metadata) if !metadata.is_dir() => {
                return Err("Managed skill folders must be regular directories.".into());
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(file_error(error)),
        }
    }
    Ok(())
}

fn finish_new_skill(db: &Database, id: &str, bundle: &Path, action: &str) -> Result<(), String> {
    if let Err(error) =
        skill_snapshot(bundle).and_then(|snapshot| record_skill(db, id, &snapshot, action))
    {
        return Err(recovery_error(
            error,
            fs::remove_dir_all(bundle).map_err(file_error),
        ));
    }
    Ok(())
}

fn duplicate_skill(db: &Database, app_data: &Path, id: &str) -> Result<String, String> {
    let path = master_skill_path(db, app_data, id)?;
    let fingerprint = skill_library::skill_bundle_fingerprint(&path)?.0;
    let result =
        skill_library::duplicate_managed_skill(app_data, &path.to_string_lossy(), &fingerprint)?;
    let duplicate = Path::new(&result.source_path);
    let new_id = master_skill_id(app_data, duplicate)?;
    finish_new_skill(db, &new_id, duplicate, "duplicated")?;
    Ok(new_id)
}

fn restore_skill(
    db: &Database,
    app_data: &Path,
    id: &str,
    expected: &str,
    payload: &str,
) -> Result<(), String> {
    let path = master_skill_path(db, app_data, id)?;
    let previous = skill_snapshot(&path)?;
    require_version(expected, &previous.fingerprint)?;
    let restore: SkillSnapshot = serde_json::from_str(payload).map_err(json_error)?;
    record_skill(db, id, &previous, "previous")?;
    replace_skill_bundle(
        &path,
        &previous,
        |stage| write_skill_snapshot(stage, &restore),
        |updated| {
            require_skill_snapshot(&restore, updated)?;
            record_skill(db, id, updated, "restored")
        },
    )
}

pub(crate) fn promote_project_skill(
    db: &Database,
    data: &Path,
    id: &str,
    expected: &crate::forge_publish::Content,
    proposal: &crate::forge_publish::Content,
    prepare: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let path = master_skill_path(db, data, id)?;
    let previous = skill_snapshot(&path)?;
    if !expected.same(&crate::forge_publish::bundle(&path)?) {
        return Err("The master skill changed after review. Preview it again.".into());
    }
    record_skill(db, id, &previous, "previous")?;
    replace_skill_bundle(
        &path,
        &previous,
        |stage| {
            prepare(stage)?;
            if !proposal.same(&crate::forge_publish::bundle(stage)?) {
                return Err("The staged skill differs from the reviewed proposal.".into());
            }
            Ok(())
        },
        |updated| record_skill(db, id, updated, "promoted"),
    )
}

fn require_skill_snapshot(expected: &SkillSnapshot, actual: &SkillSnapshot) -> Result<(), String> {
    if expected == actual {
        Ok(())
    } else {
        Err("The skill bundle changed after review. Reload it before continuing.".into())
    }
}

fn replace_skill_bundle(
    path: &Path,
    expected: &SkillSnapshot,
    prepare: impl FnOnce(&Path) -> Result<(), String>,
    record: impl FnOnce(&SkillSnapshot) -> Result<(), String>,
) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| "The master skill has no managed parent folder.".to_string())?;
    let stage = parent.join(format!(".cnerd-master-stage-{}", Uuid::new_v4()));
    let backup = parent.join(format!(".cnerd-master-backup-{}", Uuid::new_v4()));
    fs::create_dir(&stage).map_err(file_error)?;
    let mut safe_to_remove_stage = true;
    let outcome = (|| {
        prepare(&stage)?;
        let snapshot = skill_snapshot(&stage)?;
        if fs::canonicalize(path).map_err(file_error)? != path {
            return Err("The master skill location changed after review.".into());
        }
        require_skill_snapshot(expected, &skill_snapshot(path)?)?;
        swap_skill_directories(path, &stage, &backup)?;
        let displaced = skill_snapshot(&stage)
            .and_then(|displaced| require_skill_snapshot(expected, &displaced));
        let recorded = displaced.and_then(|()| record(&snapshot));
        if let Err(error) = recorded {
            let rollback = skill_snapshot(path)
                .and_then(|actual| require_skill_snapshot(&snapshot, &actual))
                .and_then(|()| swap_skill_directories(path, &stage, &backup));
            if rollback.is_err() {
                safe_to_remove_stage = false;
                return Err(recovery_error(
                    format!(
                        "{error} The displaced version is available at {}.",
                        stage.display()
                    ),
                    rollback,
                ));
            }
            return Err(error);
        }
        Ok(())
    })();
    if safe_to_remove_stage && stage.is_dir() {
        let _ = fs::remove_dir_all(stage);
    }
    outcome
}

#[cfg(target_os = "macos")]
fn swap_skill_directories(current: &Path, staged: &Path, _backup: &Path) -> Result<(), String> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};

    let current =
        CString::new(current.as_os_str().as_bytes()).map_err(|_| "Invalid skill path.")?;
    let staged =
        CString::new(staged.as_os_str().as_bytes()).map_err(|_| "Invalid staged skill path.")?;
    // Both paths are live, NUL-terminated siblings for the duration of the call.
    let result = unsafe { libc::renamex_np(current.as_ptr(), staged.as_ptr(), libc::RENAME_SWAP) };
    if result == 0 {
        Ok(())
    } else {
        Err(file_error(std::io::Error::last_os_error()))
    }
}

#[cfg(not(target_os = "macos"))]
fn swap_skill_directories(current: &Path, staged: &Path, backup: &Path) -> Result<(), String> {
    fs::rename(current, backup).map_err(file_error)?;
    if let Err(error) = fs::rename(staged, current) {
        return Err(recovery_error(
            file_error(error),
            fs::rename(backup, current).map_err(file_error),
        ));
    }
    if let Err(error) = fs::rename(backup, staged) {
        let rollback = fs::rename(current, staged)
            .and_then(|()| fs::rename(backup, current))
            .map_err(file_error);
        return Err(recovery_error(file_error(error), rollback));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> (Self, Database) {
            let path = std::env::temp_dir().join(format!("forge-master-test-{}", Uuid::new_v4()));
            fs::create_dir(&path).unwrap();
            let db = Database::open(&path.join("history.sqlite")).unwrap();
            (Self(fs::canonicalize(path).unwrap()), db)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn skill_text(name: &str, instructions: &str) -> String {
        format!("---\nname: {name}\ndescription: Example skill\n---\n\n{instructions}\n")
    }

    #[test]
    fn skill_revisions_restore_complete_bundle_and_discard_stale_changes() {
        let (fixture, db) = Fixture::new();
        let initial = skill_text("example", "First instructions");
        let id = save_skill(&db, &fixture.0, None, None, "example", &initial).unwrap();
        let path = master_skill_path(&db, &fixture.0, &id).unwrap();
        fs::create_dir_all(path.join("a/empty")).unwrap();
        fs::write(path.join("a/binary.dat"), [0, 255, 17]).unwrap();
        fs::write(
            path.join("a-first.txt"),
            "order must match the directory fingerprint",
        )
        .unwrap();
        let baseline = skill_snapshot(&path).unwrap();
        let edited = skill_text("example", "New instructions");
        save_skill(
            &db,
            &fixture.0,
            Some(&id),
            Some(&baseline.fingerprint),
            "example",
            &edited,
        )
        .unwrap();
        assert!(
            save_skill(
                &db,
                &fixture.0,
                Some(&id),
                Some(&baseline.fingerprint),
                "example",
                &initial
            )
            .is_err()
        );

        let revisions = db.master_revisions("skill", &id).unwrap();
        assert_eq!(
            revisions
                .iter()
                .map(|revision| revision.action.as_str())
                .collect::<Vec<_>>(),
            ["saved", "previous", "created"]
        );
        let previous = db
            .master_revision_snapshot("skill", &id, &revisions[1].id)
            .unwrap();
        fs::remove_file(path.join("a/binary.dat")).unwrap();
        fs::write(path.join("extra"), "added after save").unwrap();
        let current = skill_snapshot(&path).unwrap();
        restore_skill(&db, &fixture.0, &id, &current.fingerprint, &previous).unwrap();
        assert_eq!(fs::read_to_string(path.join("SKILL.md")).unwrap(), initial);
        assert_eq!(fs::read(path.join("a/binary.dat")).unwrap(), [0, 255, 17]);
        assert!(path.join("a/empty").is_dir());
        assert!(!path.join("extra").exists());
        assert_eq!(
            db.master_revisions("skill", &id).unwrap()[0].action,
            "restored"
        );
        assert_eq!(master_skills(&fixture.0).unwrap()[0].master_id, id);
    }

    #[test]
    fn skill_swap_rolls_back_when_revision_recording_fails() {
        let (fixture, db) = Fixture::new();
        let initial = skill_text("example", "Before");
        let id = save_skill(&db, &fixture.0, None, None, "example", &initial).unwrap();
        let path = master_skill_path(&db, &fixture.0, &id).unwrap();
        let previous = skill_snapshot(&path).unwrap();
        let failure = replace_skill_bundle(
            &path,
            &previous,
            |stage| {
                fs::write(stage.join("SKILL.md"), skill_text("example", "After"))
                    .map_err(file_error)
            },
            |_| Err("Injected history failure".into()),
        );
        assert_eq!(failure.unwrap_err(), "Injected history failure");
        assert_eq!(fs::read_to_string(path.join("SKILL.md")).unwrap(), initial);
        assert_eq!(db.master_revisions("skill", &id).unwrap().len(), 1);
    }

    #[test]
    fn skill_swap_preserves_displaced_original_when_rollback_would_clobber_a_concurrent_edit() {
        let (fixture, db) = Fixture::new();
        let initial = skill_text("example", "Before");
        let id = save_skill(&db, &fixture.0, None, None, "example", &initial).unwrap();
        let path = master_skill_path(&db, &fixture.0, &id).unwrap();
        let previous = skill_snapshot(&path).unwrap();
        let after = skill_text("example", "After");
        let failure = replace_skill_bundle(
            &path,
            &previous,
            |stage| fs::write(stage.join("SKILL.md"), &after).map_err(file_error),
            |_| {
                // A metadata-only edit has the same ordinary library fingerprint.
                fs::create_dir(path.join("concurrent-empty")).map_err(file_error)?;
                Err("Injected history failure".into())
            },
        )
        .unwrap_err();
        assert!(failure.contains("The displaced version is available at"));
        let stage = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|entry| {
                entry
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(".cnerd-master-stage-")
            })
            .unwrap();
        assert_eq!(fs::read_to_string(stage.join("SKILL.md")).unwrap(), initial);
        assert_eq!(fs::read_to_string(path.join("SKILL.md")).unwrap(), after);
        assert!(path.join("concurrent-empty").is_dir());
        assert_eq!(master_skills(&fixture.0).unwrap().len(), 1);
    }

    #[test]
    fn master_agent_and_team_revisions_use_stable_profile_ids_without_projects() {
        let (fixture, db) = Fixture::new();
        let agent = db
            .create_master_agent_profile(
                "Example agent",
                "Purpose",
                "First instructions",
                "read-only",
                6,
                12_000,
                900,
                20,
                &AgentExecutionTarget::default(),
            )
            .unwrap();
        let original_source = "name = \"Example agent\"\ndescription = \"Purpose\"\ndeveloper_instructions = \"First instructions\"\nmodel = \"provider-choice\"\n";
        let source = PreservedAgent {
            provider: "codex".into(),
            file_name: "example.toml".into(),
            contents: original_source.into(),
        };
        finish_new_agent(&db, &fixture.0, &agent, Some(&source), "created").unwrap();
        let baseline = agent_snapshot(&db, &fixture.0, &agent.id).unwrap();
        let mut edited = baseline.profile.clone();
        edited.instructions = "New instructions".into();
        let updated = update_agent(&db, &fixture.0, &baseline, &edited, None, "saved").unwrap();
        assert_eq!(updated.id, agent.id);
        assert!(updated.project_id.is_empty());
        assert_ne!(updated.revision, baseline.profile.revision);
        let current = agent_snapshot(&db, &fixture.0, &agent.id).unwrap();
        assert!(
            current
                .preserved
                .as_ref()
                .unwrap()
                .contents
                .contains("model = \"provider-choice\"")
        );
        let original_revision = db
            .master_revisions("agent", &agent.id)
            .unwrap()
            .pop()
            .unwrap();
        let original: AgentSnapshot = serde_json::from_str(
            &db.master_revision_snapshot("agent", &agent.id, &original_revision.id)
                .unwrap(),
        )
        .unwrap();
        update_agent(
            &db,
            &fixture.0,
            &current,
            &original.profile,
            Some(original.preserved.as_ref()),
            "restored",
        )
        .unwrap();
        assert_eq!(
            agent_snapshot(&db, &fixture.0, &agent.id)
                .unwrap()
                .preserved
                .unwrap()
                .contents,
            original.preserved.unwrap().contents
        );

        let target_before = agent_snapshot(&db, &fixture.0, &agent.id).unwrap();
        let new_target = AgentExecutionTarget {
            model_policy: "pinned".into(),
            model_id: Some("gpt-5.6".into()),
            reasoning_effort: Some("high".into()),
            ..AgentExecutionTarget::default()
        };
        let target_saved =
            set_master_agent_execution_target(&db, &fixture.0, &agent.id, new_target.clone())
                .unwrap();
        assert_eq!(target_saved.default_execution_target, new_target);
        assert_eq!(target_saved.revision, target_before.profile.revision + 1);
        let target_revision = &db.master_revisions("agent", &agent.id).unwrap()[0];
        let target_revision: AgentSnapshot = serde_json::from_str(
            &db.master_revision_snapshot("agent", &agent.id, &target_revision.id)
                .unwrap(),
        )
        .unwrap();
        assert_eq!(target_revision.profile.default_execution_target, new_target);
        assert_eq!(target_revision.preserved, target_before.preserved);
        update_agent(
            &db,
            &fixture.0,
            &target_revision,
            &target_before.profile,
            Some(target_before.preserved.as_ref()),
            "restored",
        )
        .unwrap();
        assert_eq!(
            db.get_agent_profile(&agent.id)
                .unwrap()
                .default_execution_target,
            target_before.profile.default_execution_target
        );

        let draft = AgentGroupDraft {
            name: "Example team".into(),
            description: "Team purpose".into(),
            agents: vec![AgentGroupDraftAgent {
                source_kind: "library".into(),
                source_id: agent.id,
                is_default: true,
            }],
            skill_ids: Vec::new(),
            category: "Example".into(),
            pack_version: "2.0.1".into(),
        };
        let team = create_team(&db, &draft, "created").unwrap();
        let mut changed = draft.clone();
        changed.name = "Edited team".into();
        let changed = update_team(&db, &team, &changed, "saved").unwrap();
        assert_eq!(changed.id, team.id);
        assert_eq!(changed.portable_pack_id, team.portable_pack_id);
        let restored = update_team(&db, &changed, &draft, "restored").unwrap();
        assert_eq!(restored.name, team.name);
        assert_eq!(restored.agents, team.agents);
        assert_eq!(db.master_revisions("team", &team.id).unwrap().len(), 3);
    }

    #[cfg(unix)]
    #[test]
    fn skills_reject_path_traversal_and_symbolic_links() {
        let (fixture, db) = Fixture::new();
        let root = managed_root(&fixture.0).unwrap();
        fs::create_dir_all(root.join(".agents/skills")).unwrap();
        let outside = fixture.0.join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(
            outside.join("SKILL.md"),
            skill_text("outside", "Unaffected"),
        )
        .unwrap();
        std::os::unix::fs::symlink(&outside, root.join(".agents/skills/link")).unwrap();
        assert!(master_skill_path(&db, &fixture.0, "managed:link").is_err());
        assert!(master_skill_path(&db, &fixture.0, "managed:../outside").is_err());
        let mut traversal = URL_SAFE_NO_PAD.encode(".agents/../outside");
        traversal.insert_str(0, "managed-path:");
        assert!(master_skill_path(&db, &fixture.0, &traversal).is_err());
        assert!(master_skills(&fixture.0).unwrap().is_empty());
    }
}
