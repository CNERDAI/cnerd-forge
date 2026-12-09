//! Project-scoped disconnection with an explicit, stale-checked file preview.
use crate::{
    core::{Project, ProjectSetupFile},
    persistence::Database,
    project_setup,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionRemovalPreview {
    pub project_id: String,
    pub kind: String,
    pub id: String,
    pub name: String,
    pub connections: Vec<String>,
    pub files: Vec<String>,
    pub preserved: Vec<String>,
    pub files_to_add: Vec<String>,
    pub optional_agent_files: Vec<String>,
    pub include_existing_agent_files: bool,
    pub migrate_legacy_skills: bool,
    pub blockers: Vec<String>,
    pub fingerprint: String,
}

fn canonical_name(value: &str) -> String {
    crate::skill_catalog::normalize_skill_name(value)
}

fn same_project_path(root: &Path, stored: &str, relative: &str) -> bool {
    let stored = Path::new(stored);
    let absolute = if stored.is_absolute() {
        stored.to_path_buf()
    } else {
        root.join(stored)
    };
    absolute
        .parent()
        .and_then(|parent| parent.canonicalize().ok())
        .zip(absolute.file_name())
        .is_some_and(|(parent, name)| parent.join(name) == root.join(relative))
}

fn removal_path(root: &Path, item: &ProjectSetupFile) -> Result<String, String> {
    let path = if item.kind == "skill" {
        Path::new(&item.path).parent().ok_or("Invalid skill path")?
    } else {
        Path::new(&item.path)
    };
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let relative = absolute
        .strip_prefix(root)
        .map_err(|_| "Only files in this project can be removed")?;
    if relative
        .components()
        .any(|part| !matches!(part, std::path::Component::Normal(_)))
    {
        return Err("Invalid project path".into());
    }
    let parent = absolute
        .parent()
        .ok_or("Invalid project path")?
        .canonicalize()
        .map_err(|error| error.to_string())?;
    if !parent.starts_with(root) {
        return Err("The definition's parent points outside this project".into());
    }
    Ok(relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/"))
}

// Hash complete bundles without following symlinks into library originals.
fn hash_path(path: &Path, digest: &mut Sha256) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() {
        digest.update(b"link");
        digest.update(
            fs::read_link(path)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .as_bytes(),
        );
    } else if metadata.is_dir() {
        digest.update(b"directory");
        let mut entries = fs::read_dir(path)
            .map_err(|error| error.to_string())?
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        entries.sort();
        for entry in entries {
            digest.update(entry.file_name().unwrap().to_string_lossy().as_bytes());
            hash_path(&entry, digest)?;
        }
    } else if metadata.is_file() {
        digest.update(b"file");
        digest.update(fs::read(path).map_err(|error| error.to_string())?);
    } else {
        return Err("Unsupported file type in project definition".into());
    }
    Ok(())
}

pub fn preview(
    db: &Database,
    project_id: &str,
    kind: &str,
    id: &str,
    name: &str,
    library_root: &Path,
    core_skills: &[String],
) -> Result<ConnectionRemovalPreview, String> {
    if !matches!(kind, "team" | "agent" | "skill") {
        return Err("Choose a team, agent or skill".into());
    }
    let project = db.get_project(project_id)?;
    let root = fs::canonicalize(&project.workspace_path).map_err(|error| error.to_string())?;
    let inventory =
        project_setup::inspect(project_id, &project.workspace_path, Some(library_root))?;
    let profiles = db.list_agent_profiles(project_id)?;
    let group = db.applied_project_team(project_id)?;
    let (agent_records, skill_records) = db.project_connection_records(project_id)?;
    let mut result = ConnectionRemovalPreview {
        project_id: project_id.into(),
        kind: kind.into(),
        id: id.into(),
        name: name.into(),
        connections: vec![],
        files: vec![],
        preserved: vec!["Global library originals and other projects".into()],
        files_to_add: vec![],
        optional_agent_files: vec![],
        include_existing_agent_files: false,
        migrate_legacy_skills: false,
        blockers: vec![],
        fingerprint: String::new(),
    };
    if let Err(error) = db.ensure_project_connections_idle(project_id) {
        result.blockers.push(error);
    }
    let snapshot: serde_json::Value = project
        .applied_agent_group_snapshot
        .as_deref()
        .and_then(|value| serde_json::from_str(value).ok())
        .unwrap_or_default();
    let owned_files = snapshot
        .get("projectOwnedAgentFiles")
        .and_then(|value| value.as_array());
    let source_lock: serde_json::Value = fs::read(root.join(".cnerd/sources.lock.json"))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default();
    let mut selected_files = BTreeSet::new();
    if kind == "team" {
        let group = group
            .as_ref()
            .filter(|group| group.id == id)
            .ok_or("This team is no longer applied to the project")?;
        result.name = group.name.clone();
        for member in &group.agents {
            let manual = agent_records
                .iter()
                .any(|(profile_id, source, _)| profile_id == &member.source_id && source.is_none());
            if manual {
                result
                    .preserved
                    .push(format!("{} — independently connected agent", member.name));
                continue;
            }
            result.connections.push(format!("Agent: {}", member.name));
            for file in &inventory.agents {
                let relative = removal_path(&root, file)?;
                let record_path = agent_records
                    .iter()
                    .find(|(profile_id, _, _)| profile_id == &member.source_id)
                    .and_then(|(_, _, path)| path.as_ref());
                let matches = record_path
                    .is_some_and(|path| same_project_path(&root, path, &file.path))
                    || canonical_name(&file.name) == canonical_name(&member.name);
                if !matches {
                    continue;
                }
                let owned = owned_files.is_some_and(|paths| {
                    paths
                        .iter()
                        .any(|path| path.as_str() == Some(relative.as_str()))
                }) || (owned_files.is_none()
                    && member.source_kind == "builtin-role"
                    && source_lock
                        .get("entries")
                        .and_then(|entries| entries.as_array())
                        .is_some_and(|entries| {
                            entries.iter().any(|entry| {
                                entry.get("sourceType").and_then(|value| value.as_str())
                                    == Some("cnerd-core-agent")
                                    && entry.get("destination").and_then(|value| value.as_str())
                                        == Some(relative.as_str())
                            })
                        }));
                if owned {
                    selected_files.insert(relative);
                } else {
                    result.optional_agent_files.push(relative);
                    result.preserved.push(format!(
                        "{} — existing project file (remains available)",
                        file.path
                    ));
                }
            }
        }
        for member in &group.skills {
            result
                .connections
                .push(format!("Skill association: {}", member.name));
            if core_skills.iter().any(|name| {
                canonical_name(name) == canonical_name(&member.name)
                    || member.skill_id == format!("cnerd:skill:{name}")
            }) {
                result
                    .preserved
                    .push(format!("{} — always-on application default", member.name));
                continue;
            }
            let record = skill_records
                .iter()
                .find(|(skill_id, _, _)| skill_id == &member.skill_id);
            if let Some((_, path, ownership)) = record {
                if ownership == "group-created" {
                    for file in &inventory.skills {
                        let candidate = removal_path(&root, file)?;
                        if same_project_path(&root, path, &candidate) {
                            selected_files.insert(candidate);
                        }
                    }
                } else {
                    result
                        .preserved
                        .push(format!("{} — existing project skill", member.name));
                }
            }
        }
    } else if kind == "agent" && id == "cnerd:standard-chat" {
        result.connections.push("Standard chat".into());
        result.blockers.push("Standard chat is the fallback when no team is applied. It is an application default, not a removable project connection.".into());
    } else if kind == "agent" {
        let profile = profiles.iter().find(|profile| profile.id == id);
        let file = inventory.agents.iter().find(|file| {
            file.id == id
                || id.strip_prefix(project_setup::PROJECT_AGENT_PROFILE_PREFIX)
                    == Some(file.path.as_str())
        });
        result.name = profile
            .map(|profile| profile.name.clone())
            .or_else(|| file.map(|file| file.name.clone()))
            .ok_or("This agent is no longer connected")?;
        // A portable row and runtime profile may be two views of the same agent.
        if profile.is_none() {
            if let Some(associated) = profiles
                .iter()
                .find(|profile| canonical_name(&profile.name) == canonical_name(&result.name))
            {
                result.id = associated.id.clone();
            }
        }
        result.connections.push(format!("Agent: {}", result.name));
        let recorded_path = agent_records
            .iter()
            .find(|(profile_id, _, _)| profile_id == &result.id)
            .and_then(|(_, _, path)| path.as_ref());
        for file in &inventory.agents {
            if canonical_name(&file.name) == canonical_name(&result.name)
                || recorded_path.is_some_and(|path| same_project_path(&root, path, &file.path))
            {
                selected_files.insert(removal_path(&root, file)?);
            }
        }
    } else {
        if core_skills
            .iter()
            .any(|core| core == name || id == format!("cnerd:skill:{core}"))
        {
            result.blockers.push("This is an always-on application default. It cannot currently be removed from an individual project.".into());
        }
        for file in &inventory.skills {
            if canonical_name(&file.name) == canonical_name(name) {
                selected_files.insert(removal_path(&root, file)?);
            }
        }
        let member = group.as_ref().and_then(|team| {
            team.skills
                .iter()
                .find(|skill| skill.skill_id == id || skill.name == name)
        });
        if let Some(member) = member {
            result.id = member.skill_id.clone();
        }
        if selected_files.is_empty() && member.is_none() && result.blockers.is_empty() {
            result.blockers.push("This skill is supplied by an application default or an external provider. Its project source must be disabled before it can be disconnected.".into());
        }
        result.connections.push(format!("Skill: {}", name));
    }
    result.files = selected_files.into_iter().collect();
    let mut digest = Sha256::new();
    digest.update(serde_json::to_vec(&result).map_err(|error| error.to_string())?);
    digest.update(serde_json::to_vec(&project).map_err(|error| error.to_string())?);
    digest.update(
        serde_json::to_vec(&(agent_records, skill_records)).map_err(|error| error.to_string())?,
    );
    for file in &result.files {
        hash_path(&root.join(file), &mut digest)?;
    }
    result.fingerprint = format!("{:x}", digest.finalize());
    Ok(result)
}

pub fn include_existing_agent_files(
    preview: &mut ConnectionRemovalPreview,
    workspace: &str,
) -> Result<(), String> {
    if preview.kind != "team" {
        return Err("Additional agent files can only be included in team removal".into());
    }
    preview.include_existing_agent_files = true;
    let root = fs::canonicalize(workspace).map_err(|error| error.to_string())?;
    let mut digest = Sha256::new();
    digest.update(preview.fingerprint.as_bytes());
    for relative in &preview.optional_agent_files {
        preview.preserved.retain(|message| {
            message != &format!("{relative} — existing project file (remains available)")
        });
        if !preview.files.contains(relative) {
            preview.files.push(relative.clone());
        }
        hash_path(&root.join(relative), &mut digest)?;
    }
    preview.files.sort();
    digest.update(serde_json::to_vec(&preview).map_err(|error| error.to_string())?);
    preview.fingerprint = format!("{:x}", digest.finalize());
    Ok(())
}

/// Preserve the remaining legacy defaults as explicit project files before dropping one.
pub fn include_legacy_defaults(
    preview: &mut ConnectionRemovalPreview,
    project: &Project,
    optional_sources: &[(String, PathBuf)],
) -> Result<(), String> {
    if !matches!(preview.kind.as_str(), "skill" | "team") || project.skill_scope_mode != "legacy" {
        return Ok(());
    }
    if preview.kind == "skill"
        && !optional_sources
            .iter()
            .any(|(name, _)| canonical_name(name) == canonical_name(&preview.name))
    {
        return Ok(());
    }
    preview.migrate_legacy_skills = true;
    preview
        .blockers
        .retain(|message| !message.starts_with("This skill is supplied by"));
    let mut digest = Sha256::new();
    digest.update(preview.fingerprint.as_bytes());
    for (name, source) in optional_sources {
        if preview.kind == "skill" && canonical_name(name) == canonical_name(&preview.name) {
            continue;
        }
        let relative = format!(".agents/skills/{name}");
        if preview.kind == "team" {
            preview.files.retain(|path| path != &relative);
        }
        if fs::symlink_metadata(Path::new(&project.workspace_path).join(&relative)).is_err() {
            preview.files_to_add.push(relative);
            hash_path(source, &mut digest)?;
        }
        preview
            .preserved
            .push(format!("{name} — retained as an explicit project skill"));
    }
    digest.update(serde_json::to_vec(&preview).map_err(|error| error.to_string())?);
    preview.fingerprint = format!("{:x}", digest.finalize());
    Ok(())
}

fn copy_bundle(source: &Path, destination: &Path) -> Result<(), String> {
    fs::create_dir_all(destination).map_err(|error| error.to_string())?;
    for entry in fs::read_dir(source).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let metadata = entry.file_type().map_err(|error| error.to_string())?;
        let target = destination.join(entry.file_name());
        if metadata.is_dir() {
            copy_bundle(&entry.path(), &target)?;
        } else if metadata.is_file() {
            fs::copy(entry.path(), target).map_err(|error| error.to_string())?;
        } else {
            return Err("Bundled skills must contain regular files only".into());
        }
    }
    Ok(())
}

pub fn apply(
    db: &Database,
    preview: &ConnectionRemovalPreview,
    expected_fingerprint: &str,
    optional_sources: &[(String, PathBuf)],
) -> Result<Project, String> {
    if preview.fingerprint != expected_fingerprint {
        return Err(
            "This removal preview is stale. Review the current project before removing anything."
                .into(),
        );
    }
    if !preview.blockers.is_empty() {
        return Err(preview.blockers.join(" "));
    }
    db.ensure_project_connections_idle(&preview.project_id)?;
    let project = db.get_project(&preview.project_id)?;
    let root = fs::canonicalize(&project.workspace_path).map_err(|error| error.to_string())?;
    let backup = root
        .join(".cnerd")
        .join("removed-connections")
        .join(uuid::Uuid::new_v4().to_string());
    // Reject redirected backup directories; backup must remain inside this workspace.
    let mut directory = root.clone();
    for part in [".cnerd", "removed-connections"] {
        directory.push(part);
        if let Ok(metadata) = fs::symlink_metadata(&directory) {
            if metadata.file_type().is_symlink() {
                return Err("The project backup directory must not be a link".into());
            }
        }
    }
    fs::create_dir_all(&backup).map_err(|error| error.to_string())?;
    fs::write(
        backup.join("removal.json"),
        serde_json::to_vec_pretty(preview).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut added: Vec<PathBuf> = Vec::new();
    let result = (|| {
        for relative in &preview.files_to_add {
            let destination = root.join(relative);
            if fs::symlink_metadata(&destination).is_ok() {
                return Err("The project changed; refresh the removal preview".into());
            }
            let name = destination
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or("Invalid skill name")?;
            let source = optional_sources
                .iter()
                .find(|(candidate, _)| candidate == name)
                .ok_or("The retained default is no longer available")?;
            fs::create_dir_all(destination.parent().unwrap()).map_err(|error| error.to_string())?;
            if !destination
                .parent()
                .unwrap()
                .canonicalize()
                .map_err(|error| error.to_string())?
                .starts_with(&root)
            {
                return Err("The project skill folder points outside the project".into());
            }
            added.push(destination.clone());
            copy_bundle(&source.1, &destination)?;
        }
        for relative in &preview.files {
            let source = root.join(relative);
            let destination = backup.join("files").join(relative);
            fs::create_dir_all(destination.parent().unwrap()).map_err(|error| error.to_string())?;
            fs::rename(&source, &destination)
                .map_err(|error| format!("Could not remove {relative}: {error}"))?;
            moved.push((source, destination));
        }
        if preview.kind == "team" {
            db.continue_without_agent_group(&preview.project_id)
        } else {
            db.remove_project_connection(
                &preview.project_id,
                &preview.kind,
                &preview.id,
                preview.migrate_legacy_skills,
            )
        }
    })();
    if let Err(error) = result {
        let mut recovery = Vec::new();
        for path in added.iter().rev() {
            if let Err(error) = fs::remove_dir_all(path) {
                recovery.push(error.to_string());
            }
        }
        for (source, destination) in moved.iter().rev() {
            if let Err(error) = fs::rename(destination, source) {
                recovery.push(error.to_string());
            }
        }
        return Err(if recovery.is_empty() {
            error
        } else {
            format!(
                "{error}. Files remain recoverable at {}: {}",
                backup.display(),
                recovery.join("; ")
            )
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        agent_profiles,
        core::{AgentExecutionTarget, AgentGroupDraft, AgentGroupDraftAgent},
        workspace::WorkspaceStatus,
    };
    fn fixture() -> (PathBuf, Database, Project) {
        let root =
            std::env::temp_dir().join(format!("cnerd-connection-removal-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&root).unwrap();
        let db = Database::open(&root.join("test.sqlite")).unwrap();
        let project = db
            .upsert_project(&WorkspaceStatus {
                name: "Removal fixture".into(),
                workspace_path: root.to_string_lossy().into_owned(),
                workspace_kind: "folder".into(),
                branch: "local".into(),
                is_dirty: false,
            })
            .unwrap();
        (root, db, project)
    }
    #[test]
    fn team_removal_preserves_manual_agents_and_library_originals() {
        let (root, db, project) = fixture();
        let create = |name: &str| {
            db.create_agent_profile(
                &project.id,
                name,
                "Fixture agent",
                "Review supplied evidence",
                agent_profiles::READ_ONLY,
                4,
                8000,
                600,
                12,
                &AgentExecutionTarget::default(),
            )
            .unwrap()
        };
        let lead = create("Team lead");
        let manual = create("Manual specialist");
        db.set_agent_profile_link(&project.id, &manual.id, true)
            .unwrap();
        let group = db
            .create_agent_group(&AgentGroupDraft {
                name: "Fixture team".into(),
                description: "Test project ownership".into(),
                agents: vec![
                    AgentGroupDraftAgent {
                        source_kind: "library".into(),
                        source_id: lead.id.clone(),
                        is_default: true,
                    },
                    AgentGroupDraftAgent {
                        source_kind: "library".into(),
                        source_id: manual.id.clone(),
                        is_default: false,
                    },
                ],
                skill_ids: vec![],
                category: "Custom".into(),
                pack_version: "1.0.0".into(),
            })
            .unwrap();
        let application = db
            .preview_agent_group_application(&project.id, &group.id)
            .unwrap();
        db.commit_agent_group_application(
            &project.id,
            &group.id,
            &application.preview_fingerprint,
            &serde_json::to_string(&group).unwrap(),
            &[],
            &[],
        )
        .unwrap();
        let removal = preview(
            &db,
            &project.id,
            "team",
            &group.id,
            &group.name,
            &root.join("library"),
            &[],
        )
        .unwrap();
        assert!(
            removal
                .preserved
                .iter()
                .any(|item| item.contains("Manual specialist"))
        );
        apply(&db, &removal, &removal.fingerprint, &[]).unwrap();
        assert!(
            db.get_project(&project.id)
                .unwrap()
                .primary_agent_group_id
                .is_none()
        );
        let profiles = db.list_agent_profiles(&project.id).unwrap();
        assert_eq!(profiles.len(), 1);
        assert_eq!(profiles[0].id, manual.id);
        assert!(db.get_agent_profile(&lead.id).is_ok());
        assert_eq!(db.get_agent_group(&group.id).unwrap().agents.len(), 2);
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn removing_builtin_member_persists_without_changing_library_team() {
        let (root, db, project) = fixture();
        let group = db
            .list_agent_groups(false)
            .unwrap()
            .into_iter()
            .find(|group| group.software_delivery)
            .unwrap();
        let application = db
            .preview_agent_group_application(&project.id, &group.id)
            .unwrap();
        db.commit_agent_group_application(
            &project.id,
            &group.id,
            &application.preview_fingerprint,
            &serde_json::to_string(&group).unwrap(),
            &[],
            &[],
        )
        .unwrap();
        let lead = db
            .list_agent_profiles(&project.id)
            .unwrap()
            .into_iter()
            .find(|profile| profile.is_default)
            .unwrap();
        db.remove_project_connection(&project.id, "agent", &lead.id, false)
            .unwrap();
        assert!(
            !db.list_agent_profiles(&project.id)
                .unwrap()
                .iter()
                .any(|profile| profile.id == lead.id)
        );
        assert_eq!(db.get_agent_group(&group.id).unwrap().agents.len(), 4);
        assert!(!db.project_supports_software_delivery(&project.id).unwrap());
        drop(db);
        let reopened = Database::open(&root.join("test.sqlite")).unwrap();
        assert_eq!(
            reopened
                .applied_project_team(&project.id)
                .unwrap()
                .unwrap()
                .agents
                .len(),
            3
        );
        assert_eq!(reopened.list_agent_profiles(&project.id).unwrap().len(), 3);
        drop(reopened);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn complete_skill_bundle_is_backed_up_and_stale_previews_are_rejected() {
        let (root, db, project) = fixture();
        let skill = root.join(".agents/skills/local-test");
        fs::create_dir_all(skill.join("references")).unwrap();
        fs::write(
            skill.join("SKILL.md"),
            "---\nname: local-test\ndescription: Test fixture\n---\nRead the references.",
        )
        .unwrap();
        fs::write(skill.join("references/example.txt"), "original").unwrap();
        let before = preview(
            &db,
            &project.id,
            "skill",
            "local-test",
            "local-test",
            &root.join("library"),
            &[],
        )
        .unwrap();
        fs::write(skill.join("references/example.txt"), "updated").unwrap();
        let fresh = preview(
            &db,
            &project.id,
            "skill",
            "local-test",
            "local-test",
            &root.join("library"),
            &[],
        )
        .unwrap();
        assert!(
            apply(&db, &fresh, &before.fingerprint, &[])
                .unwrap_err()
                .contains("stale")
        );
        assert!(skill.exists());
        apply(&db, &fresh, &fresh.fingerprint, &[]).unwrap();
        assert!(!skill.exists());
        let backup = fs::read_dir(root.join(".cnerd/removed-connections"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(
            fs::read_to_string(
                backup.join("files/.agents/skills/local-test/references/example.txt")
            )
            .unwrap(),
            "updated"
        );
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn always_on_skills_explain_why_removal_is_unavailable() {
        let (root, db, project) = fixture();
        let removal = preview(
            &db,
            &project.id,
            "skill",
            "cnerd:skill:core",
            "core",
            &root.join("library"),
            &["core".into()],
        )
        .unwrap();
        assert!(removal.blockers[0].contains("always-on"));
        assert!(apply(&db, &removal, &removal.fingerprint, &[]).is_err());
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn legacy_removal_preserves_other_optional_skills_as_project_files() {
        let (root, db, project) = fixture();
        let sources = root.join("bundled");
        for name in ["remove-me", "keep-me"] {
            fs::create_dir_all(sources.join(name)).unwrap();
            fs::write(
                sources.join(name).join("SKILL.md"),
                format!("---\nname: {name}\ndescription: Fixture\n---\nInstructions"),
            )
            .unwrap();
        }
        // Simulate a legacy project without depending on legacy database migrations.
        let mut legacy = project.clone();
        legacy.skill_scope_mode = "legacy".into();
        let optional = vec![
            ("remove-me".into(), sources.join("remove-me")),
            ("keep-me".into(), sources.join("keep-me")),
        ];
        let mut removal = preview(
            &db,
            &project.id,
            "skill",
            "cnerd:skill:remove-me",
            "remove-me",
            &root.join("library"),
            &[],
        )
        .unwrap();
        include_legacy_defaults(&mut removal, &legacy, &optional).unwrap();
        assert!(removal.blockers.is_empty());
        assert_eq!(removal.files_to_add, vec![".agents/skills/keep-me"]);
        apply(&db, &removal, &removal.fingerprint, &optional).unwrap();
        assert!(root.join(".agents/skills/keep-me/SKILL.md").is_file());
        assert!(!root.join(".agents/skills/remove-me").exists());
        assert_eq!(
            db.get_project(&project.id).unwrap().skill_scope_mode,
            "group"
        );
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn team_removal_distinguishes_created_and_adopted_skill_bundles() {
        let (root, db, project) = fixture();
        let mut group = db
            .list_agent_groups(false)
            .unwrap()
            .into_iter()
            .find(|group| group.software_delivery)
            .unwrap();
        let mut records = vec![];
        for (name, ownership) in [
            ("created-skill", "group-created"),
            ("manual-skill", "adopted"),
        ] {
            let directory = root.join(".agents/skills").join(name);
            fs::create_dir_all(&directory).unwrap();
            fs::write(
                directory.join("SKILL.md"),
                format!("---\nname: {name}\ndescription: Fixture\n---\nInstructions"),
            )
            .unwrap();
            group.skills.push(crate::core::AgentGroupSkill {
                skill_id: name.into(),
                name: name.into(),
                description: "Fixture".into(),
                source_kind: "library".into(),
                position: 1,
                available: true,
            });
            records.push((
                name.into(),
                directory.to_string_lossy().into_owned(),
                ownership.into(),
                "fixture".into(),
            ));
        }
        let application = db
            .preview_agent_group_application(&project.id, &group.id)
            .unwrap();
        db.commit_agent_group_application(
            &project.id,
            &group.id,
            &application.preview_fingerprint,
            &serde_json::to_string(&group).unwrap(),
            &[],
            &records,
        )
        .unwrap();
        // Applying the same team again must not reclassify its own files as manual.
        let application = db
            .preview_agent_group_application(&project.id, &group.id)
            .unwrap();
        records[0].2 = "adopted".into();
        db.commit_agent_group_application(
            &project.id,
            &group.id,
            &application.preview_fingerprint,
            &serde_json::to_string(&group).unwrap(),
            &[],
            &records,
        )
        .unwrap();
        let removal = preview(
            &db,
            &project.id,
            "team",
            &group.id,
            &group.name,
            &root.join("library"),
            &["common-sense-ui".into()],
        )
        .unwrap();
        assert_eq!(removal.files, vec![".agents/skills/created-skill"]);
        apply(&db, &removal, &removal.fingerprint, &[]).unwrap();
        assert!(root.join(".agents/skills/manual-skill/SKILL.md").exists());
        assert!(!root.join(".agents/skills/created-skill").exists());
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn linked_skill_removal_never_moves_the_library_original() {
        let (root, db, project) = fixture();
        let original = root.join("library/linked-skill");
        fs::create_dir_all(&original).unwrap();
        fs::write(
            original.join("SKILL.md"),
            "---\nname: linked-skill\ndescription: Fixture\n---\nInstructions",
        )
        .unwrap();
        fs::create_dir_all(root.join(".agents/skills")).unwrap();
        std::os::unix::fs::symlink(&original, root.join(".agents/skills/linked-skill")).unwrap();
        let removal = preview(
            &db,
            &project.id,
            "skill",
            "linked-skill",
            "linked-skill",
            &root.join("library"),
            &[],
        )
        .unwrap();
        apply(&db, &removal, &removal.fingerprint, &[]).unwrap();
        assert!(original.join("SKILL.md").is_file());
        assert!(fs::symlink_metadata(root.join(".agents/skills/linked-skill")).is_err());
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn active_work_blocks_removal_without_touching_files() {
        let (root, db, project) = fixture();
        let agent = db
            .create_agent_profile(
                &project.id,
                "Busy agent",
                "Fixture",
                "Inspect evidence",
                agent_profiles::READ_ONLY,
                4,
                8000,
                600,
                12,
                &AgentExecutionTarget::default(),
            )
            .unwrap();
        db.set_agent_profile_link(&project.id, &agent.id, true)
            .unwrap();
        let agent = db
            .get_agent_profile_for_project(&project.id, &agent.id)
            .unwrap();
        db.create_session(&project.id, "codex", "fixture-session", &agent, &[])
            .unwrap();
        let removal = preview(
            &db,
            &project.id,
            "agent",
            &agent.id,
            &agent.name,
            &root.join("library"),
            &[],
        )
        .unwrap();
        assert!(
            removal
                .blockers
                .iter()
                .any(|message| message.contains("active project work"))
        );
        assert!(apply(&db, &removal, &removal.fingerprint, &[]).is_err());
        assert_eq!(db.list_agent_profiles(&project.id).unwrap().len(), 1);
        assert!(!root.join(".cnerd/removed-connections").exists());
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn database_failure_restores_staged_project_files() {
        let (root, db, project) = fixture();
        let skill = root.join(".agents/skills/rollback-test");
        fs::create_dir_all(&skill).unwrap();
        fs::write(
            skill.join("SKILL.md"),
            "---\nname: rollback-test\ndescription: Fixture\n---\nInstructions",
        )
        .unwrap();
        let removal = preview(
            &db,
            &project.id,
            "skill",
            "rollback-test",
            "rollback-test",
            &root.join("library"),
            &[],
        )
        .unwrap();
        let blocker = rusqlite::Connection::open(root.join("test.sqlite")).unwrap();
        blocker.execute_batch("CREATE TRIGGER fail_removal BEFORE UPDATE ON projects BEGIN SELECT RAISE(ABORT, 'fixture database failure'); END;").unwrap();
        assert!(
            apply(&db, &removal, &removal.fingerprint, &[])
                .unwrap_err()
                .contains("fixture database failure")
        );
        assert!(skill.join("SKILL.md").is_file());
        assert!(
            db.get_project(&project.id)
                .unwrap()
                .primary_agent_group_id
                .is_none()
        );
        drop(blocker);
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn team_removal_includes_owned_agent_files_and_preserves_existing_ones() {
        for include_existing in [false, true] {
            let (root, db, project) = fixture();
            let group = db
                .list_agent_groups(false)
                .unwrap()
                .into_iter()
                .find(|group| group.software_delivery)
                .unwrap();
            let directory = root.join(".codex/agents");
            fs::create_dir_all(&directory).unwrap();
            for name in ["Builder", "Reviewer"] {
                fs::write(
                    directory.join(format!("{}.toml", name.to_lowercase())),
                    format!(
                        r#"name = "{name}"
description = "Fixture"
developer_instructions = "Inspect evidence"
"#
                    ),
                )
                .unwrap();
            }
            let mut snapshot = serde_json::to_value(&group).unwrap();
            snapshot["projectOwnedAgentFiles"] = serde_json::json!([".codex/agents/builder.toml"]);
            let application = db
                .preview_agent_group_application(&project.id, &group.id)
                .unwrap();
            db.commit_agent_group_application(
                &project.id,
                &group.id,
                &application.preview_fingerprint,
                &snapshot.to_string(),
                &[],
                &[],
            )
            .unwrap();
            let mut removal = preview(
                &db,
                &project.id,
                "team",
                &group.id,
                &group.name,
                &root.join("library"),
                &[],
            )
            .unwrap();
            assert_eq!(removal.files, vec![".codex/agents/builder.toml"]);
            assert!(
                removal
                    .preserved
                    .iter()
                    .any(|item| item.contains("reviewer.toml"))
            );
            if include_existing {
                include_existing_agent_files(&mut removal, &project.workspace_path).unwrap();
                assert!(
                    removal
                        .files
                        .contains(&".codex/agents/reviewer.toml".into())
                );
            }
            apply(&db, &removal, &removal.fingerprint, &[]).unwrap();
            assert!(!directory.join("builder.toml").exists());
            assert_eq!(directory.join("reviewer.toml").exists(), !include_existing);
            drop(db);
            fs::remove_dir_all(root).unwrap();
        }
    }
    #[test]
    fn legacy_team_removal_keeps_optional_defaults_and_explains_core_skills() {
        let (root, db, project) = fixture();
        let group = db
            .list_agent_groups(false)
            .unwrap()
            .into_iter()
            .find(|group| group.software_delivery)
            .unwrap();
        let application = db
            .preview_agent_group_application(&project.id, &group.id)
            .unwrap();
        db.commit_agent_group_application(
            &project.id,
            &group.id,
            &application.preview_fingerprint,
            &serde_json::to_string(&group).unwrap(),
            &[],
            &[],
        )
        .unwrap();
        let mut legacy = db.get_project(&project.id).unwrap();
        legacy.skill_scope_mode = "legacy".into();
        let source = root.join("bundled/loopy");
        fs::create_dir_all(&source).unwrap();
        fs::write(
            source.join("SKILL.md"),
            "---\nname: loopy\ndescription: Fixture\n---\nInstructions",
        )
        .unwrap();
        let optional = vec![("loopy".into(), source)];
        let mut removal = preview(
            &db,
            &project.id,
            "team",
            &group.id,
            &group.name,
            &root.join("library"),
            &["common-sense-ui".into()],
        )
        .unwrap();
        assert!(
            removal
                .preserved
                .iter()
                .any(|entry| entry.contains("Common Sense UI") && entry.contains("always-on"))
        );
        include_legacy_defaults(&mut removal, &legacy, &optional).unwrap();
        assert_eq!(removal.files_to_add, vec![".agents/skills/loopy"]);
        apply(&db, &removal, &removal.fingerprint, &optional).unwrap();
        assert!(root.join(".agents/skills/loopy/SKILL.md").is_file());
        assert!(
            db.get_project(&project.id)
                .unwrap()
                .primary_agent_group_id
                .is_none()
        );
        drop(db);
        fs::remove_dir_all(root).unwrap();
    }
}
