use std::{
    fs,
    io::Write,
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::core::AgentProfile;

const MANAGED_AGENT_DIRECTORY: &str = "agent-library/codex/agents";
const PRESERVED_AGENT_DIRECTORY: &str = "agent-library/sources";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PreservedAgentManifest {
    provider: String,
    file_name: String,
    fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreservedAgentSource {
    pub provider: String,
    pub file_name: String,
    pub path: PathBuf,
    pub fingerprint: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentAttachmentState {
    pub state: String,
    pub project_path: String,
    pub source_path: String,
    pub source_fingerprint: String,
    pub project_fingerprint: Option<String>,
    pub provider: String,
}

pub fn agent_library_root(app_data_root: &Path) -> Result<PathBuf, String> {
    let root = app_data_root.join("agent-library");
    fs::create_dir_all(&root)
        .map_err(|error| format!("Could not create the CNERD Agent Library: {error}"))?;
    fs::canonicalize(&root)
        .map_err(|error| format!("Could not resolve the CNERD Agent Library: {error}"))
}

pub fn managed_agent_root(app_data_root: &Path) -> Result<PathBuf, String> {
    let root = app_data_root.join(MANAGED_AGENT_DIRECTORY);
    fs::create_dir_all(&root)
        .map_err(|error| format!("Could not create the CNERD Agent Library: {error}"))?;
    fs::canonicalize(&root)
        .map_err(|error| format!("Could not resolve the CNERD Agent Library: {error}"))
}

pub fn sync_project_agent(
    app_data_root: &Path,
    workspace_path: &str,
    profile: &AgentProfile,
) -> Result<PathBuf, String> {
    if profile.kind != "custom" {
        return Err("Only CNERD library agents can be linked into a project.".to_string());
    }
    if profile.state != "active" {
        return Err("Restore this agent before linking it to a project.".to_string());
    }

    let (source, provider, file_name, _) = agent_source_spec(app_data_root, profile)?;

    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let agent_directory = ensure_project_agent_directory(&project_root, &provider)?;
    let target = agent_directory.join(&file_name);
    match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            let resolved = fs::canonicalize(&target)
                .map_err(|error| format!("The current project agent link is broken: {error}"))?;
            if resolved != source {
                return Err(
                    "A different symbolic link occupies this managed project-agent path."
                        .to_string(),
                );
            }
        }
        Ok(_) => {
            return Err(
                "A project file occupies this managed agent path. Move it before linking the CNERD agent."
                    .to_string(),
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            create_file_link(&source, &target)?;
        }
        Err(error) => return Err(format!("Could not inspect the project agent path: {error}")),
    }
    if fs::canonicalize(&target).ok().as_deref() != Some(source.as_path()) {
        let _ = fs::remove_file(&target);
        return Err("The project agent link could not be verified.".to_string());
    }
    Ok(target)
}

pub fn project_attachment_state(
    app_data_root: &Path,
    workspace_path: &str,
    profile: &AgentProfile,
) -> Result<AgentAttachmentState, String> {
    let (source, provider, file_name, source_fingerprint) =
        agent_source_spec(app_data_root, profile)?;
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let relative = provider_relative_path(&provider, &file_name)?;
    let target = project_root.join(&relative);
    let mut project_fingerprint = None;
    let state = match fs::symlink_metadata(&target) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => "missing",
        Err(_) => "modified",
        Ok(metadata) if metadata.file_type().is_symlink() => {
            if fs::canonicalize(&target).ok().as_deref() == Some(source.as_path()) {
                "linked"
            } else {
                "modified"
            }
        }
        Ok(metadata) if metadata.is_file() => match fs::read(&target) {
            Ok(contents) => {
                let current = fingerprint(&contents);
                project_fingerprint = Some(current.clone());
                if current == source_fingerprint {
                    "exact"
                } else {
                    "modified"
                }
            }
            Err(_) => "modified",
        },
        Ok(_) => "modified",
    };
    Ok(AgentAttachmentState {
        state: state.to_string(),
        project_path: relative.to_string_lossy().replace('\\', "/"),
        source_path: source.to_string_lossy().to_string(),
        source_fingerprint,
        project_fingerprint,
        provider,
    })
}

pub fn copy_project_agent(
    app_data_root: &Path,
    workspace_path: &str,
    profile: &AgentProfile,
    replace: bool,
) -> Result<crate::core::ProjectSkillMutationResult, String> {
    if profile.kind != "custom" || profile.state != "active" {
        return Err("Only active CNERD Library agents can be copied into a project.".to_string());
    }
    let (source, provider, file_name, source_fingerprint) =
        agent_source_spec(app_data_root, profile)?;
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let relative = provider_relative_path(&provider, &file_name)?;
    let target = project_root.join(&relative);
    let mut backup_path = None;
    match fs::symlink_metadata(&target) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not inspect the project agent: {error}")),
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err("This agent is linked. Choose Make portable to replace the link with a verified project copy.".to_string());
        }
        Ok(metadata) if metadata.is_file() => {
            let current = fs::read(&target)
                .map_err(|error| format!("Could not read the project agent: {error}"))?;
            if fingerprint(&current) == source_fingerprint {
                return Ok(crate::core::ProjectSkillMutationResult {
                    action: "exact".to_string(),
                    project_path: target.to_string_lossy().to_string(),
                    global_path: Some(source.to_string_lossy().to_string()),
                    backup_path: None,
                    fingerprint: source_fingerprint,
                });
            }
            if !replace {
                return Err("The project agent was edited locally. Review and confirm replacement before updating it.".to_string());
            }
            let backup = app_data_root
                .join("agent-imports")
                .join(Uuid::new_v4().to_string())
                .join(&relative);
            fs::create_dir_all(
                backup
                    .parent()
                    .ok_or_else(|| "The agent backup path is invalid.".to_string())?,
            )
            .map_err(|error| format!("Could not create the agent backup folder: {error}"))?;
            fs::copy(&target, &backup)
                .map_err(|error| format!("Could not back up the project agent: {error}"))?;
            if fs::read(&backup).map(|bytes| fingerprint(&bytes)).ok()
                != Some(fingerprint(&current))
            {
                return Err(
                    "The project agent was not changed because its backup did not verify."
                        .to_string(),
                );
            }
            backup_path = Some(backup.to_string_lossy().to_string());
        }
        Ok(_) => return Err("The project agent destination is not a regular file.".to_string()),
    }
    let directory = ensure_project_agent_directory(&project_root, &provider)?;
    let temporary = directory.join(format!(".cnerd-agent-copy-{}", Uuid::new_v4()));
    fs::copy(&source, &temporary)
        .map_err(|error| format!("Could not stage the portable agent copy: {error}"))?;
    if fs::read(&temporary).map(|bytes| fingerprint(&bytes)).ok()
        != Some(source_fingerprint.clone())
    {
        let _ = fs::remove_file(&temporary);
        return Err("The portable agent copy did not match the library source.".to_string());
    }
    if target.exists() {
        let rollback = directory.join(format!(".cnerd-agent-original-{}", Uuid::new_v4()));
        fs::rename(&target, &rollback)
            .map_err(|error| format!("Could not stage the existing project agent: {error}"))?;
        if let Err(error) = fs::rename(&temporary, &target) {
            let _ = fs::rename(&rollback, &target);
            let _ = fs::remove_file(&temporary);
            return Err(format!(
                "Could not install the portable agent copy: {error}"
            ));
        }
        fs::remove_file(&rollback).map_err(|error| {
            format!("Could not remove the replaced agent temporary file: {error}")
        })?;
    } else {
        fs::rename(&temporary, &target)
            .map_err(|error| format!("Could not install the portable agent copy: {error}"))?;
    }
    Ok(crate::core::ProjectSkillMutationResult {
        action: if backup_path.is_some() {
            "replaced"
        } else {
            "created"
        }
        .to_string(),
        project_path: target.to_string_lossy().to_string(),
        global_path: Some(source.to_string_lossy().to_string()),
        backup_path,
        fingerprint: source_fingerprint,
    })
}

pub fn copy_builtin_agent_to_project(
    workspace_path: &str,
    profile: &AgentProfile,
) -> Result<crate::core::ProjectSkillMutationResult, String> {
    if profile.kind != "builtin" || profile.state != "active" {
        return Err(
            "Only active built-in CNERD agents can be copied by an Agent Team.".to_string(),
        );
    }
    let safe_role = profile.role.chars().all(|character| {
        character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || matches!(character, '-' | '_')
    });
    if !safe_role {
        return Err("The built-in agent role is not safe for a project file name.".to_string());
    }
    let contents = render_agent_definition(profile)?;
    let source_fingerprint = fingerprint(contents.as_bytes());
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let directory = ensure_project_agent_directory(&project_root, "codex")?;
    let target = directory.join(format!("cnerd-{}.toml", profile.role));
    match fs::symlink_metadata(&target) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not inspect the project agent: {error}")),
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(
                "A project link occupies this built-in agent path and was left unchanged."
                    .to_string(),
            );
        }
        Ok(metadata) if metadata.is_file() => {
            let current = fs::read(&target)
                .map_err(|error| format!("Could not read the project agent: {error}"))?;
            if fingerprint(&current) == source_fingerprint {
                return Ok(crate::core::ProjectSkillMutationResult {
                    action: "exact".to_string(),
                    project_path: target.to_string_lossy().to_string(),
                    global_path: None,
                    backup_path: None,
                    fingerprint: source_fingerprint,
                });
            }
            return Err(
                "The project has its own version of this built-in agent and it was left unchanged."
                    .to_string(),
            );
        }
        Ok(_) => return Err("The built-in agent destination is not a regular file.".to_string()),
    }
    let temporary = directory.join(format!(".cnerd-agent-copy-{}", Uuid::new_v4()));
    fs::write(&temporary, contents.as_bytes())
        .map_err(|error| format!("Could not stage the built-in project agent: {error}"))?;
    if fs::read(&temporary).map(|bytes| fingerprint(&bytes)).ok()
        != Some(source_fingerprint.clone())
    {
        let _ = fs::remove_file(&temporary);
        return Err("The built-in agent copy did not verify.".to_string());
    }
    fs::rename(&temporary, &target)
        .map_err(|error| format!("Could not install the built-in project agent: {error}"))?;
    Ok(crate::core::ProjectSkillMutationResult {
        action: "created".to_string(),
        project_path: target.to_string_lossy().to_string(),
        global_path: None,
        backup_path: None,
        fingerprint: source_fingerprint,
    })
}

pub fn materialize_project_agent(
    app_data_root: &Path,
    workspace_path: &str,
    profile: &AgentProfile,
) -> Result<crate::core::ProjectSkillMutationResult, String> {
    let state = project_attachment_state(app_data_root, workspace_path, profile)?;
    if state.state != "linked" {
        return Err("Only a linked CNERD Library agent can be made portable.".to_string());
    }
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let target = project_root.join(&state.project_path);
    let parent = target
        .parent()
        .ok_or_else(|| "The project agent path is invalid.".to_string())?;
    let temporary = parent.join(format!(".cnerd-agent-copy-{}", Uuid::new_v4()));
    fs::copy(&state.source_path, &temporary)
        .map_err(|error| format!("Could not stage the portable agent copy: {error}"))?;
    if fs::read(&temporary).map(|bytes| fingerprint(&bytes)).ok()
        != Some(state.source_fingerprint.clone())
    {
        let _ = fs::remove_file(&temporary);
        return Err("The portable agent copy did not match the linked source.".to_string());
    }
    fs::remove_file(&target)
        .map_err(|error| format!("Could not remove the project agent link: {error}"))?;
    if let Err(error) = fs::rename(&temporary, &target) {
        let _ = create_file_link(Path::new(&state.source_path), &target);
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "Could not install the portable agent copy: {error}"
        ));
    }
    Ok(crate::core::ProjectSkillMutationResult {
        action: "materialized".to_string(),
        project_path: target.to_string_lossy().to_string(),
        global_path: Some(state.source_path),
        backup_path: None,
        fingerprint: state.source_fingerprint,
    })
}

fn agent_source_spec(
    app_data_root: &Path,
    profile: &AgentProfile,
) -> Result<(PathBuf, String, String, String), String> {
    let managed_source = write_managed_agent(app_data_root, profile)?;
    let (source, provider, file_name, fingerprint) =
        if let Some(preserved) = preserved_agent_source(app_data_root, &profile.id)? {
            (
                preserved.path,
                preserved.provider,
                preserved.file_name,
                preserved.fingerprint,
            )
        } else {
            let contents = fs::read(&managed_source)
                .map_err(|error| format!("Could not read the managed agent source: {error}"))?;
            (
                managed_source,
                "codex".to_string(),
                managed_file_name(&profile.id),
                fingerprint(&contents),
            )
        };
    Ok((source, provider, file_name, fingerprint))
}

fn provider_relative_path(provider: &str, file_name: &str) -> Result<PathBuf, String> {
    validate_preserved_identity(provider, file_name)?;
    let namespace = match provider {
        "codex" => ".codex",
        "claude" => ".claude",
        _ => return Err("The library agent provider is not supported.".to_string()),
    };
    Ok(PathBuf::from(namespace).join("agents").join(file_name))
}

pub fn write_managed_agent(
    app_data_root: &Path,
    profile: &AgentProfile,
) -> Result<PathBuf, String> {
    if profile.kind != "custom" {
        return Err("Only CNERD library agents have managed definitions.".to_string());
    }

    let target = managed_agent_root(app_data_root)?.join(managed_file_name(&profile.id));
    write_agent_definition(&target, profile)?;
    Ok(target)
}

pub fn preserve_project_agent(
    app_data_root: &Path,
    profile_id: &str,
    provider: &str,
    file_name: &str,
    contents: &str,
) -> Result<PreservedAgentSource, String> {
    validate_preserved_identity(provider, file_name)?;
    let root = preserved_agent_root(app_data_root)?;
    let target = root.join(profile_storage_name(profile_id));
    if target.exists() {
        return Err(
            "A preserved source package already exists for this library agent.".to_string(),
        );
    }

    let staging = root.join(format!(".cnerd-agent-source-{}", Uuid::new_v4()));
    fs::create_dir(&staging)
        .map_err(|error| format!("Could not prepare the library source package: {error}"))?;
    let fingerprint = fingerprint(contents.as_bytes());
    let manifest = PreservedAgentManifest {
        provider: provider.to_string(),
        file_name: file_name.to_string(),
        fingerprint: fingerprint.clone(),
    };
    if let Err(error) = write_preserved_package(&staging, &manifest, contents) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    if let Err(error) = fs::rename(&staging, &target) {
        let _ = fs::remove_dir_all(&staging);
        return Err(format!(
            "Could not install the verified library source package: {error}"
        ));
    }
    read_preserved_package(&target).map(|source| PreservedAgentSource {
        provider: source.provider,
        file_name: source.file_name,
        path: source.path,
        fingerprint: source.fingerprint,
    })
}

pub fn update_preserved_agent_source(
    app_data_root: &Path,
    profile: &AgentProfile,
) -> Result<Option<PreservedAgentSource>, String> {
    let Some(current) = preserved_agent_source(app_data_root, &profile.id)? else {
        return Ok(None);
    };
    let contents = fs::read_to_string(&current.path)
        .map_err(|error| format!("Could not read the preserved agent source: {error}"))?;
    let updated = match current.provider.as_str() {
        "codex" => update_codex_source(&contents, profile)?,
        "claude" => update_claude_source(&contents, profile)?,
        _ => return Err("The preserved agent provider is not supported.".to_string()),
    };
    replace_preserved_agent_source(
        app_data_root,
        &profile.id,
        &current.provider,
        &current.file_name,
        &updated,
    )
    .map(Some)
}

pub(crate) fn replace_preserved_agent_source(
    app_data_root: &Path,
    profile_id: &str,
    provider: &str,
    file_name: &str,
    contents: &str,
) -> Result<PreservedAgentSource, String> {
    if preserved_agent_source(app_data_root, profile_id)?.is_none() {
        return preserve_project_agent(app_data_root, profile_id, provider, file_name, contents);
    }
    validate_preserved_identity(provider, file_name)?;
    let root = preserved_agent_root(app_data_root)?;
    let target = root.join(profile_storage_name(profile_id));
    let staging = root.join(format!(".cnerd-agent-source-{}", Uuid::new_v4()));
    fs::create_dir(&staging)
        .map_err(|error| format!("Could not stage the updated library source: {error}"))?;
    let manifest = PreservedAgentManifest {
        provider: provider.to_string(),
        file_name: file_name.to_string(),
        fingerprint: fingerprint(contents.as_bytes()),
    };
    if let Err(error) = write_preserved_package(&staging, &manifest, contents) {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    let backup = root.join(format!(".cnerd-agent-source-backup-{}", Uuid::new_v4()));
    fs::rename(&target, &backup)
        .map_err(|error| format!("Could not stage the current library source: {error}"))?;
    if let Err(error) = fs::rename(&staging, &target) {
        let _ = fs::rename(&backup, &target);
        let _ = fs::remove_dir_all(&staging);
        return Err(format!(
            "Could not install the updated library source: {error}"
        ));
    }
    fs::remove_dir_all(&backup)
        .map_err(|error| format!("Could not remove the replaced library source: {error}"))?;
    read_preserved_package(&target)
}

pub fn preserved_agent_source(
    app_data_root: &Path,
    profile_id: &str,
) -> Result<Option<PreservedAgentSource>, String> {
    let root = preserved_agent_root(app_data_root)?;
    let target = root.join(profile_storage_name(profile_id));
    if !target.exists() {
        return Ok(None);
    }
    read_preserved_package(&target).map(Some)
}

pub fn remove_preserved_agent(app_data_root: &Path, profile_id: &str) -> Result<(), String> {
    let target = preserved_agent_root(app_data_root)?.join(profile_storage_name(profile_id));
    match fs::remove_dir_all(&target) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Could not remove the preserved agent source package: {error}"
        )),
    }
}

pub fn project_linked_profile_id(
    app_data_root: &Path,
    workspace_path: &str,
    relative_path: &str,
    profiles: &[AgentProfile],
) -> Result<String, String> {
    let relative = validate_project_agent_relative_path(relative_path)?;
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let target = project_root.join(&relative);
    let metadata = fs::symlink_metadata(&target)
        .map_err(|error| format!("Could not inspect the linked project agent: {error}"))?;
    if !metadata.file_type().is_symlink() {
        return Err("Only a linked CNERD Library agent can be unlinked here.".to_string());
    }
    let resolved = fs::canonicalize(&target)
        .map_err(|error| format!("The linked project agent could not be resolved: {error}"))?;
    for profile in profiles.iter().filter(|profile| profile.kind == "custom") {
        let (expected_source, expected_relative) =
            project_agent_link_spec(app_data_root, &profile.id)?;
        if expected_relative == relative
            && fs::canonicalize(expected_source).ok().as_deref() == Some(resolved.as_path())
        {
            return Ok(profile.id.clone());
        }
    }
    Err("The linked project agent does not match a CNERD Library master.".to_string())
}

pub fn unlink_project_agent(
    app_data_root: &Path,
    workspace_path: &str,
    profile_id: &str,
) -> Result<(), String> {
    let (source, relative) = project_agent_link_spec(app_data_root, profile_id)?;
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let target = project_root.join(relative);
    let metadata = match fs::symlink_metadata(&target) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => {
            return Err(format!(
                "Could not inspect the linked project agent: {error}"
            ));
        }
    };
    if !metadata.file_type().is_symlink() {
        return Err(
            "The managed project-agent path is now a regular file and was left unchanged."
                .to_string(),
        );
    }
    let resolved = fs::canonicalize(&target)
        .map_err(|error| format!("The linked project agent could not be resolved: {error}"))?;
    let expected_source = fs::canonicalize(&source)
        .map_err(|error| format!("The library agent source could not be resolved: {error}"))?;
    if resolved != expected_source {
        return Err("Only the matching CNERD Agent Library link can be removed.".to_string());
    }
    fs::remove_file(&target).map_err(|error| format!("Could not unlink the project agent: {error}"))
}

pub fn remove_managed_agent(app_data_root: &Path, profile_id: &str) -> Result<(), String> {
    let target = managed_agent_root(app_data_root)?.join(managed_file_name(profile_id));
    match fs::remove_file(&target) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!(
            "Could not remove the managed agent definition: {error}"
        )),
    }
}

pub(crate) fn managed_file_name(profile_id: &str) -> String {
    format!("{}.toml", profile_storage_name(profile_id))
}

fn profile_storage_name(profile_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(profile_id.as_bytes());
    let digest = format!("{:x}", hasher.finalize());
    format!("cnerd-{}", &digest[..16])
}

fn write_agent_definition(path: &Path, profile: &AgentProfile) -> Result<(), String> {
    let contents = render_agent_definition(profile)?;
    let parent = path
        .parent()
        .ok_or_else(|| "The managed agent definition has no parent folder.".to_string())?;
    let temporary = parent.join(format!(".cnerd-agent-{}", Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| format!("Could not stage the managed agent definition: {error}"))?;
    if let Err(error) = file.write_all(contents.as_bytes()) {
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "Could not write the managed agent definition: {error}"
        ));
    }
    drop(file);
    let backup = parent.join(format!(".cnerd-agent-backup-{}", Uuid::new_v4()));
    let had_existing = path.exists();
    if had_existing {
        fs::rename(path, &backup)
            .map_err(|error| format!("Could not stage the current agent definition: {error}"))?;
    }
    if let Err(error) = fs::rename(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        if had_existing {
            let _ = fs::rename(&backup, path);
        }
        return Err(format!(
            "Could not install the managed agent definition: {error}"
        ));
    }
    if had_existing {
        fs::remove_file(&backup)
            .map_err(|error| format!("Could not remove the replaced agent definition: {error}"))?;
    }
    Ok(())
}

fn render_agent_definition(profile: &AgentProfile) -> Result<String, String> {
    let name = serde_json::to_string(profile.name.trim())
        .map_err(|error| format!("Could not encode the agent name: {error}"))?;
    let description = serde_json::to_string(profile.description.trim())
        .map_err(|error| format!("Could not encode the agent description: {error}"))?;
    let instructions = serde_json::to_string(profile.instructions.trim())
        .map_err(|error| format!("Could not encode the agent instructions: {error}"))?;
    let sandbox = serde_json::to_string(profile.sandbox_mode.trim())
        .map_err(|error| format!("Could not encode the agent sandbox: {error}"))?;
    Ok(format!(
        "# Managed by CNerd Forge. Edit the master agent in CNERD.\nname = {name}\ndescription = {description}\ndeveloper_instructions = {instructions}\nsandbox_mode = {sandbox}\n"
    ))
}

pub(crate) fn render_codex_project_agent(profile: &AgentProfile) -> Result<String, String> {
    let mut contents = String::from("# Managed by CNerd Forge. Edit the master agent in Forge.\n");
    let mut field = |name, value: &str| -> Result<(), String> {
        // TOML basic strings use \uNNNN escapes for control characters.
        let encoded = serde_json::to_string(value.trim())
            .map_err(|e| e.to_string())?
            .replace('\u{7f}', "\\u007f");
        contents.push_str(&format!("{name} = {encoded}\n"));
        Ok(())
    };
    field("name", &profile.name)?;
    field("description", &profile.description)?;
    field("developer_instructions", &profile.instructions)?;
    let target = &profile.default_execution_target;
    if target.provider_id != crate::providers::CODEX_PROVIDER_ID {
        return Err(
            "Select a Codex execution preference before publishing this agent to Codex.".into(),
        );
    }
    if let Some(model) = &target.model_id {
        field("model", model)?;
    }
    if let Some(effort) = &target.reasoning_effort {
        field("model_reasoning_effort", effort)?;
    }
    Ok(contents)
}

fn ensure_project_agent_directory(project_root: &Path, provider: &str) -> Result<PathBuf, String> {
    let provider_directory = match provider {
        "codex" => project_root.join(".codex"),
        "claude" => project_root.join(".claude"),
        _ => return Err("The library agent provider is not supported.".to_string()),
    };
    let agents = provider_directory.join("agents");
    for directory in [&provider_directory, &agents] {
        match fs::symlink_metadata(directory) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err(
                    "The project .codex/agents path must use ordinary directories.".to_string(),
                );
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(directory).map_err(|error| {
                    format!("Could not create the project agent directory: {error}")
                })?;
            }
            Err(error) => {
                return Err(format!(
                    "Could not inspect the project agent directory: {error}"
                ));
            }
        }
    }
    Ok(agents)
}

fn preserved_agent_root(app_data_root: &Path) -> Result<PathBuf, String> {
    let root = app_data_root.join(PRESERVED_AGENT_DIRECTORY);
    fs::create_dir_all(&root)
        .map_err(|error| format!("Could not create the agent source library: {error}"))?;
    fs::canonicalize(&root)
        .map_err(|error| format!("Could not resolve the agent source library: {error}"))
}

fn validate_preserved_identity(provider: &str, file_name: &str) -> Result<(), String> {
    let path = Path::new(file_name);
    let simple_name = path.components().count() == 1
        && matches!(path.components().next(), Some(Component::Normal(_)));
    let supported_extension = match provider {
        "codex" => path.extension().and_then(|value| value.to_str()) == Some("toml"),
        "claude" => path.extension().and_then(|value| value.to_str()) == Some("md"),
        _ => false,
    };
    if !simple_name || !supported_extension {
        return Err("The project agent source name or provider is not supported.".to_string());
    }
    Ok(())
}

fn write_preserved_package(
    package: &Path,
    manifest: &PreservedAgentManifest,
    contents: &str,
) -> Result<(), String> {
    validate_preserved_identity(&manifest.provider, &manifest.file_name)?;
    let source = package.join(&manifest.file_name);
    let manifest_path = package.join("manifest.json");
    fs::write(&source, contents)
        .map_err(|error| format!("Could not write the preserved agent source: {error}"))?;
    let manifest_contents = serde_json::to_vec_pretty(manifest)
        .map_err(|error| format!("Could not encode the agent source manifest: {error}"))?;
    fs::write(&manifest_path, manifest_contents)
        .map_err(|error| format!("Could not write the agent source manifest: {error}"))?;
    let verified = read_preserved_package(package)?;
    if verified.fingerprint != manifest.fingerprint {
        return Err("The library source copy did not pass fingerprint verification.".to_string());
    }
    Ok(())
}

fn read_preserved_package(package: &Path) -> Result<PreservedAgentSource, String> {
    if !fs::symlink_metadata(package)
        .map_err(|error| error.to_string())?
        .is_dir()
    {
        return Err("The preserved agent package must be an ordinary directory.".into());
    }
    let manifest_path = package.join("manifest.json");
    if !fs::symlink_metadata(&manifest_path)
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("The preserved agent manifest must be an ordinary file.".into());
    }
    let manifest: PreservedAgentManifest = serde_json::from_slice(
        &fs::read(&manifest_path)
            .map_err(|error| format!("Could not read the agent source manifest: {error}"))?,
    )
    .map_err(|error| format!("Could not decode the agent source manifest: {error}"))?;
    validate_preserved_identity(&manifest.provider, &manifest.file_name)?;
    let package_root = fs::canonicalize(package)
        .map_err(|error| format!("Could not resolve the agent source package: {error}"))?;
    let source_path = package.join(&manifest.file_name);
    if !fs::symlink_metadata(&source_path)
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("The preserved agent source must be an ordinary file.".into());
    }
    let source = fs::canonicalize(source_path)
        .map_err(|error| format!("Could not resolve the preserved agent source: {error}"))?;
    if !source.starts_with(&package_root) || !source.is_file() {
        return Err("The preserved agent source is outside its library package.".to_string());
    }
    let contents = fs::read(&source)
        .map_err(|error| format!("Could not verify the preserved agent source: {error}"))?;
    let actual_fingerprint = fingerprint(&contents);
    if actual_fingerprint != manifest.fingerprint {
        return Err("The preserved agent source no longer matches its manifest.".to_string());
    }
    Ok(PreservedAgentSource {
        provider: manifest.provider,
        file_name: manifest.file_name,
        path: source,
        fingerprint: actual_fingerprint,
    })
}

fn project_agent_link_spec(
    app_data_root: &Path,
    profile_id: &str,
) -> Result<(PathBuf, PathBuf), String> {
    if let Some(source) = preserved_agent_source(app_data_root, profile_id)? {
        let namespace = match source.provider.as_str() {
            "codex" => ".codex",
            "claude" => ".claude",
            _ => return Err("The preserved agent provider is not supported.".to_string()),
        };
        return Ok((
            source.path,
            PathBuf::from(namespace)
                .join("agents")
                .join(source.file_name),
        ));
    }
    Ok((
        managed_agent_root(app_data_root)?.join(managed_file_name(profile_id)),
        PathBuf::from(".codex")
            .join("agents")
            .join(managed_file_name(profile_id)),
    ))
}

fn validate_project_agent_relative_path(relative_path: &str) -> Result<PathBuf, String> {
    let path = Path::new(relative_path);
    let components = path.components().collect::<Vec<_>>();
    let normal = |index: usize| {
        components
            .get(index)
            .and_then(|component| component.as_os_str().to_str())
    };
    let supported = !path.is_absolute()
        && components.len() == 3
        && components
            .iter()
            .all(|component| matches!(component, Component::Normal(_)))
        && matches!(normal(0), Some(".codex" | ".claude"))
        && normal(1) == Some("agents")
        && normal(2).is_some_and(|name| {
            (normal(0) == Some(".codex") && name.ends_with(".toml"))
                || (normal(0) == Some(".claude") && name.ends_with(".md"))
        });
    if !supported {
        return Err("The project agent path is not supported.".to_string());
    }
    Ok(path.to_path_buf())
}

pub(crate) fn rename_imported_source(
    provider: &str,
    contents: &str,
    name: &str,
) -> Result<String, String> {
    if provider == "codex" {
        let mut document =
            toml::from_str::<toml::Table>(contents).map_err(|error| error.to_string())?;
        document.insert("name".into(), toml::Value::String(name.to_owned()));
        return toml::to_string(&document).map_err(|error| error.to_string());
    }
    let body = contents
        .strip_prefix("---\n")
        .ok_or("The agent is missing frontmatter.")?;
    let (frontmatter, rest) = body
        .split_once("\n---")
        .ok_or("The agent frontmatter is incomplete.")?;
    let name = serde_json::to_string(name).map_err(|error| error.to_string())?;
    Ok(format!(
        "---\n{}\n---{rest}",
        replace_yaml_scalar(frontmatter, "name", &name)
    ))
}

fn update_codex_source(contents: &str, profile: &AgentProfile) -> Result<String, String> {
    let mut updated = contents.to_string();
    for (key, value) in [
        ("name", profile.name.as_str()),
        ("description", profile.description.as_str()),
        ("developer_instructions", profile.instructions.as_str()),
        ("sandbox_mode", profile.sandbox_mode.as_str()),
    ] {
        let encoded = serde_json::to_string(value)
            .map_err(|error| format!("Could not encode the updated agent source: {error}"))?;
        updated = replace_toml_assignment(&updated, key, &encoded);
    }
    Ok(updated)
}

fn replace_toml_assignment(contents: &str, key: &str, encoded: &str) -> String {
    if let Some((start, end)) = toml_assignment_range(contents, key) {
        return format!(
            "{}{} = {}{}",
            &contents[..start],
            key,
            encoded,
            &contents[end..]
        );
    }
    format!(
        "{}{}{} = {}\n",
        contents,
        if contents.ends_with('\n') || contents.is_empty() {
            ""
        } else {
            "\n"
        },
        key,
        encoded
    )
}

fn toml_assignment_range(contents: &str, key: &str) -> Option<(usize, usize)> {
    let mut offset = 0;
    for line in contents.split_inclusive('\n') {
        let line_without_newline = line.strip_suffix('\n').unwrap_or(line);
        let trimmed = line_without_newline.trim_start();
        let Some(rest) = trimmed.strip_prefix(key) else {
            offset += line.len();
            continue;
        };
        if !rest.trim_start().starts_with('=') {
            offset += line.len();
            continue;
        }
        let value = rest.trim_start().strip_prefix('=')?.trim_start();
        let assignment_start = offset + (line_without_newline.len() - trimmed.len());
        if let Some(delimiter) = ["\"\"\"", "'''"]
            .into_iter()
            .find(|delimiter| value.starts_with(delimiter))
        {
            let value_start = offset + line_without_newline.find(value)?;
            let after_open = value_start + delimiter.len();
            let closing = contents[after_open..].find(delimiter)? + after_open + delimiter.len();
            let assignment_end = contents[closing..]
                .find('\n')
                .map(|relative| closing + relative)
                .unwrap_or(contents.len());
            return Some((assignment_start, assignment_end));
        }
        return Some((assignment_start, offset + line_without_newline.len()));
    }
    None
}

fn update_claude_source(contents: &str, profile: &AgentProfile) -> Result<String, String> {
    let Some(after_open) = contents.strip_prefix("---\n") else {
        return Err("The preserved Claude agent no longer has valid frontmatter.".to_string());
    };
    let Some(frontmatter_end) = after_open.find("\n---") else {
        return Err("The preserved Claude agent frontmatter is not closed.".to_string());
    };
    let frontmatter = &after_open[..frontmatter_end];
    let name = serde_json::to_string(profile.name.trim())
        .map_err(|error| format!("Could not encode the Claude agent name: {error}"))?;
    let description = serde_json::to_string(profile.description.trim())
        .map_err(|error| format!("Could not encode the Claude agent description: {error}"))?;
    let frontmatter = replace_yaml_scalar(frontmatter, "name", &name);
    let frontmatter = replace_yaml_scalar(&frontmatter, "description", &description);
    Ok(format!(
        "---\n{}\n---\n\n{}\n",
        frontmatter,
        profile.instructions.trim()
    ))
}

fn replace_yaml_scalar(frontmatter: &str, key: &str, encoded: &str) -> String {
    let mut found = false;
    let mut output = frontmatter
        .lines()
        .map(|line| {
            if line
                .split_once(':')
                .is_some_and(|(candidate, _)| candidate.trim() == key)
            {
                found = true;
                format!("{key}: {encoded}")
            } else {
                line.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    if !found {
        output.push_str(&format!("\n{key}: {encoded}"));
    }
    output
}

fn fingerprint(contents: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(contents);
    format!("{:x}", hasher.finalize())
}

#[cfg(unix)]
fn create_file_link(source: &Path, target: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(source, target)
        .map_err(|error| format!("Could not link the CNERD agent into the project: {error}"))
}

#[cfg(windows)]
fn create_file_link(source: &Path, target: &Path) -> Result<(), String> {
    std::os::windows::fs::symlink_file(source, target)
        .map_err(|error| format!("Could not link the CNERD agent into the project: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_profile() -> AgentProfile {
        AgentProfile {
            id: "library-agent".to_string(),
            project_id: "project".to_string(),
            role: "custom:library-agent".to_string(),
            kind: "custom".to_string(),
            state: "active".to_string(),
            base_role: None,
            name: "Release Reviewer".to_string(),
            description: "Review releases before shipping.".to_string(),
            base_instructions: "Check the release.".to_string(),
            additional_instructions: String::new(),
            instructions: "Check the release.\nReport blockers.".to_string(),
            sandbox_mode: "read-only".to_string(),
            context_file_limit: 8,
            context_token_budget: 12_000,
            run_seconds: 900,
            tool_call_limit: 20,
            default_execution_target: Default::default(),
            is_default: false,
            revision: 1,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn managed_agent_is_rendered_linked_and_unlinked() {
        let root = std::env::temp_dir().join(format!("cnerd-agent-link-{}", Uuid::new_v4()));
        let app_data = root.join("app-data");
        let project = root.join("project");
        fs::create_dir_all(&app_data).expect("create app data");
        fs::create_dir_all(&project).expect("create project");
        let profile = fixture_profile();

        let managed = write_managed_agent(&app_data, &profile)
            .expect("write managed agent without a project link");
        assert!(managed.is_file());
        assert!(
            fs::read_to_string(&managed)
                .expect("read managed definition")
                .contains("developer_instructions")
        );

        let link = sync_project_agent(&app_data, project.to_str().expect("utf8 project"), &profile)
            .expect("sync managed agent");
        assert!(
            fs::symlink_metadata(&link)
                .expect("link metadata")
                .file_type()
                .is_symlink()
        );
        let contents = fs::read_to_string(&link).expect("read linked definition");
        assert!(contents.contains("name = \"Release Reviewer\""));
        assert!(contents.contains("sandbox_mode = \"read-only\""));

        unlink_project_agent(
            &app_data,
            project.to_str().expect("utf8 project"),
            &profile.id,
        )
        .expect("unlink managed agent");
        assert!(fs::symlink_metadata(&link).is_err());
        assert!(
            managed_agent_root(&app_data)
                .expect("managed root")
                .join(managed_file_name(&profile.id))
                .is_file()
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn managed_agent_is_copied_without_a_live_library_dependency() {
        let root = std::env::temp_dir().join(format!("cnerd-agent-copy-{}", Uuid::new_v4()));
        let app_data = root.join("app-data");
        let project = root.join("project");
        fs::create_dir_all(&app_data).expect("create app data");
        fs::create_dir_all(&project).expect("create project");
        let profile = fixture_profile();

        let result = copy_project_agent(
            &app_data,
            project.to_str().expect("utf8 project"),
            &profile,
            false,
        )
        .expect("copy managed agent");
        assert_eq!(result.action, "created");
        let target = PathBuf::from(&result.project_path);
        assert!(target.is_file());
        assert!(
            !fs::symlink_metadata(&target)
                .expect("target metadata")
                .file_type()
                .is_symlink()
        );
        let state =
            project_attachment_state(&app_data, project.to_str().expect("utf8 project"), &profile)
                .expect("attachment state");
        assert_eq!(state.state, "exact");

        fs::write(&target, "project-owned edits\n").expect("edit project copy");
        let modified =
            project_attachment_state(&app_data, project.to_str().expect("utf8 project"), &profile)
                .expect("modified attachment state");
        assert_eq!(modified.state, "modified");
        assert!(
            copy_project_agent(
                &app_data,
                project.to_str().expect("utf8 project"),
                &profile,
                false,
            )
            .expect_err("protect project edits")
            .contains("edited locally")
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn linked_agent_only_becomes_a_copy_after_explicit_materialization() {
        let root = std::env::temp_dir().join(format!("cnerd-agent-portable-{}", Uuid::new_v4()));
        let app_data = root.join("app-data");
        let project = root.join("project");
        fs::create_dir_all(&app_data).expect("create app data");
        fs::create_dir_all(&project).expect("create project");
        let profile = fixture_profile();
        let link = sync_project_agent(&app_data, project.to_str().expect("utf8 project"), &profile)
            .expect("link managed agent");
        assert_eq!(
            project_attachment_state(&app_data, project.to_str().expect("utf8 project"), &profile,)
                .expect("linked state")
                .state,
            "linked"
        );

        let result =
            materialize_project_agent(&app_data, project.to_str().expect("utf8 project"), &profile)
                .expect("make portable");
        assert_eq!(result.action, "materialized");
        assert!(
            !fs::symlink_metadata(&link)
                .expect("copy metadata")
                .file_type()
                .is_symlink()
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn builtin_team_agent_is_written_as_a_regular_project_file() {
        let root = std::env::temp_dir().join(format!("cnerd-builtin-copy-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create project");
        let mut profile = fixture_profile();
        profile.kind = "builtin".to_string();
        profile.role = "reviewer".to_string();

        let result = copy_builtin_agent_to_project(root.to_str().expect("utf8 project"), &profile)
            .expect("copy built-in agent");
        assert_eq!(result.action, "created");
        assert!(Path::new(&result.project_path).ends_with(".codex/agents/cnerd-reviewer.toml"));
        assert!(
            !fs::symlink_metadata(&result.project_path)
                .expect("project agent metadata")
                .file_type()
                .is_symlink()
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn preserved_codex_source_links_exact_file_and_keeps_provider_fields() {
        let root = std::env::temp_dir().join(format!("cnerd-agent-source-{}", Uuid::new_v4()));
        let app_data = root.join("app-data");
        let project = root.join("project");
        fs::create_dir_all(&app_data).expect("create app data");
        fs::create_dir_all(&project).expect("create project");
        let mut profile = fixture_profile();
        let contents = "name = \"Release Reviewer\"\ndescription = \"Review releases before shipping.\"\nmodel = \"gpt-5.6\"\nmodel_reasoning_effort = \"high\"\ndeveloper_instructions = \"\"\"\nCheck the release.\nReport blockers.\n\"\"\"\nsandbox_mode = \"read-only\"\n";

        let preserved = preserve_project_agent(
            &app_data,
            &profile.id,
            "codex",
            "release-reviewer.toml",
            contents,
        )
        .expect("preserve source");
        assert_eq!(
            fs::read_to_string(&preserved.path).expect("read preserved source"),
            contents
        );

        let link = sync_project_agent(&app_data, project.to_str().expect("utf8 project"), &profile)
            .expect("link preserved source");
        assert!(link.ends_with(".codex/agents/release-reviewer.toml"));
        assert_eq!(
            project_linked_profile_id(
                &app_data,
                project.to_str().expect("utf8 project"),
                ".codex/agents/release-reviewer.toml",
                &[profile.clone()],
            )
            .expect("resolve linked profile"),
            profile.id
        );
        assert_eq!(fs::read_to_string(&link).expect("read link"), contents);

        profile.name = "Release Gate".to_string();
        profile.instructions = "Run the final release gate.".to_string();
        update_preserved_agent_source(&app_data, &profile).expect("update preserved source");
        let updated = fs::read_to_string(&link).expect("read updated link");
        assert!(updated.contains("name = \"Release Gate\""));
        assert!(updated.contains("developer_instructions = \"Run the final release gate.\""));
        assert!(updated.contains("model = \"gpt-5.6\""));
        assert!(updated.contains("model_reasoning_effort = \"high\""));

        unlink_project_agent(
            &app_data,
            project.to_str().expect("utf8 project"),
            &profile.id,
        )
        .expect("unlink preserved source");
        assert!(fs::symlink_metadata(&link).is_err());
        assert!(preserved.path.is_file());
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn preserved_claude_source_returns_to_the_claude_agent_path() {
        let root = std::env::temp_dir().join(format!("cnerd-agent-claude-{}", Uuid::new_v4()));
        let app_data = root.join("app-data");
        let project = root.join("project");
        fs::create_dir_all(&app_data).expect("create app data");
        fs::create_dir_all(&project).expect("create project");
        let profile = fixture_profile();
        let contents = "---\nname: release-reviewer\ndescription: Review releases before shipping.\ntools: Read, Grep\n---\n\n# Release Reviewer\n\nCheck the release.\n";
        preserve_project_agent(
            &app_data,
            &profile.id,
            "claude",
            "release-reviewer.md",
            contents,
        )
        .expect("preserve Claude source");

        let link = sync_project_agent(&app_data, project.to_str().expect("utf8 project"), &profile)
            .expect("link Claude source");
        assert!(link.ends_with(".claude/agents/release-reviewer.md"));
        assert_eq!(
            fs::read_to_string(&link).expect("read Claude link"),
            contents
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }
}
