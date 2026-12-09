use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

use chrono::Utc;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{
    agent_profiles,
    core::{
        AgentExecutionTarget, AgentProfile, ProjectSetupFile, ProjectSetupInventory,
        ProjectSkillMutationResult,
    },
    providers, skill_library,
};

const MAX_PREVIEW_BYTES: u64 = 16 * 1024;
const MAX_GUIDANCE_FILES: usize = 64;
const MAX_SCAN_DEPTH: usize = 24;
const MAX_SUPPORT_FILES: usize = 1_000;
const MAX_DEFINITION_BYTES: usize = 64 * 1024;
pub const PROJECT_AGENT_PROFILE_PREFIX: &str = "project-file:";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectAgentSource {
    pub provider: String,
    pub file_name: String,
    pub contents: String,
    pub name: String,
    pub description: String,
    pub instructions: String,
    pub sandbox_mode: String,
    pub fingerprint: String,
}

const STARTER_AGENTS_MD: &str = r#"# Project Agent Instructions

## Objective

Make focused, reviewable changes that directly support the requested project outcome.

## Working rules

- Read this file before changing the project.
- Inspect existing code and project conventions before adding new patterns.
- Prefer deterministic tools and local evidence over assumptions.
- Preserve user work and unrelated changes.
- Ask before destructive actions, external publishing, credential use, or writes outside this project.
- Keep project-specific agents in `.codex/agents` or `.claude/agents`.
- Keep project-specific skills in `.agents/skills`, `.codex/skills`, or `.claude/skills`.

## Verification

- Run the smallest relevant formatter, checks, and tests after changes.
- Report what changed, what was verified, and any remaining limitation.
"#;

pub fn ensure_root_guidance(workspace_path: &str) -> Result<bool, String> {
    let root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("Could not resolve the project folder: {error}"))?;
    let target = root.join("AGENTS.md");
    match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err("The project AGENTS.md cannot be a symbolic link.".to_string());
        }
        Ok(metadata) if metadata.is_file() => return Ok(false),
        Ok(_) => return Err("The project AGENTS.md path is not a regular file.".to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not inspect the project AGENTS.md: {error}")),
    }

    let mut file = match OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        Err(error) => return Err(format!("Could not create the project AGENTS.md: {error}")),
    };
    if let Err(error) = file.write_all(STARTER_AGENTS_MD.as_bytes()) {
        let _ = fs::remove_file(&target);
        return Err(format!("Could not populate the project AGENTS.md: {error}"));
    }
    Ok(true)
}

pub fn create_definition(
    workspace_path: &str,
    kind: &str,
    provider: &str,
    name: &str,
    description: &str,
) -> Result<ProjectSkillMutationResult, String> {
    validate_identifier(name)?;
    let description = description.trim();
    if description.is_empty() {
        return Err("Add a short description before creating the definition.".to_string());
    }
    if description.chars().count() > 500 {
        return Err("Keep the description under 500 characters.".to_string());
    }
    let relative = definition_relative_path(kind, provider, name)?;
    let contents = starter_definition(kind, provider, name, description)?;
    create_definition_file(workspace_path, kind, &relative, &contents)
}

pub fn save_definition(
    workspace_path: &str,
    kind: &str,
    relative_path: &str,
    contents: &str,
    backup_root: &Path,
) -> Result<ProjectSkillMutationResult, String> {
    let root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("Could not resolve the open project: {error}"))?;
    let relative = validate_relative_definition_path(kind, relative_path)?;
    let target = root.join(&relative);
    if kind == "skill" && target.is_file() {
        return skill_library::save_project_skill(
            workspace_path,
            relative_path,
            contents,
            backup_root,
        );
    }

    let provider = provider_for_definition(kind, &relative)?;
    validate_definition_contents(kind, provider, contents)?;
    if !target.starts_with(&root) {
        return Err("The project definition path is outside the open project.".to_string());
    }
    match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
            return Err("Project definitions must be regular files.".to_string());
        }
        Ok(metadata) => {
            if metadata.len() > MAX_PREVIEW_BYTES {
                return Err(
                    "This definition is larger than the safe in-app editor limit. Use a full file editor."
                        .to_string(),
                );
            }
            let canonical_target = fs::canonicalize(&target)
                .map_err(|error| format!("Could not resolve the project definition: {error}"))?;
            if !canonical_target.starts_with(&root) {
                return Err("The project definition resolves outside the open project.".to_string());
            }
            let backup = backup_definition_file(&root, &target, backup_root, "edit")?;
            replace_definition_file(&target, contents)?;
            Ok(ProjectSkillMutationResult {
                action: "saved".to_string(),
                project_path: target.to_string_lossy().to_string(),
                global_path: None,
                backup_path: Some(backup.to_string_lossy().to_string()),
                fingerprint: fingerprint(contents.as_bytes()),
            })
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && kind == "skill" => {
            create_definition_file(workspace_path, kind, &relative, contents)
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(
            "The project definition is no longer available. Create it again instead.".to_string(),
        ),
        Err(error) => Err(format!("Could not inspect the project definition: {error}")),
    }
}

pub fn read_project_agent_source(
    workspace_path: &str,
    relative_path: &str,
) -> Result<ProjectAgentSource, String> {
    let root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("Could not resolve the open project: {error}"))?;
    let relative = validate_relative_definition_path("agent", relative_path)?;
    let provider = provider_for_definition("agent", &relative)?;
    let target = root.join(&relative);
    let metadata = fs::symlink_metadata(&target)
        .map_err(|error| format!("Could not inspect the project agent: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("Only a project-owned agent file can be moved to the library.".to_string());
    }
    if metadata.len() > MAX_DEFINITION_BYTES as u64 {
        return Err(format!(
            "Keep project agents under {} KB before moving them to the library.",
            MAX_DEFINITION_BYTES / 1024
        ));
    }
    let canonical_target = fs::canonicalize(&target)
        .map_err(|error| format!("Could not resolve the project agent: {error}"))?;
    if !canonical_target.starts_with(&root) {
        return Err("The project agent resolves outside the open project.".to_string());
    }
    let contents = fs::read_to_string(&canonical_target)
        .map_err(|error| format!("Could not read the project agent: {error}"))?;
    validate_definition_contents("agent", provider, &contents)?;
    let file_name = relative
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| "The project agent file name is not valid UTF-8.".to_string())?
        .to_string();
    let fallback_name = relative
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("Imported agent")
        .to_string();
    let (name, description, instructions, sandbox_mode) = match provider {
        "codex" => (
            toml_string(&contents, "name").unwrap_or(fallback_name),
            toml_string(&contents, "description")
                .ok_or_else(|| "The Codex agent description could not be read.".to_string())?,
            toml_string(&contents, "developer_instructions").ok_or_else(|| {
                "The Codex agent developer instructions could not be read.".to_string()
            })?,
            toml_string(&contents, "sandbox_mode").unwrap_or_else(|| "read-only".to_string()),
        ),
        "claude" => (
            frontmatter_value(&contents, "name").unwrap_or(fallback_name),
            frontmatter_value(&contents, "description")
                .ok_or_else(|| "The Claude agent description could not be read.".to_string())?,
            markdown_body(&contents)
                .ok_or_else(|| "The Claude agent instructions could not be read.".to_string())?,
            "read-only".to_string(),
        ),
        _ => return Err("The project agent provider is not supported.".to_string()),
    };
    Ok(ProjectAgentSource {
        provider: provider.to_string(),
        file_name,
        fingerprint: fingerprint(contents.as_bytes()),
        contents,
        name,
        description,
        instructions,
        sandbox_mode,
    })
}

pub fn project_agent_profile(
    project_id: &str,
    workspace_path: &str,
    profile_id: &str,
) -> Result<AgentProfile, String> {
    let relative_path = profile_id
        .strip_prefix(PROJECT_AGENT_PROFILE_PREFIX)
        .ok_or_else(|| "The selected project agent is invalid.".to_string())?;
    let source = read_project_agent_source(workspace_path, relative_path)?;
    let defaults = agent_profiles::default_for_role(agent_profiles::BUILDER)
        .ok_or_else(|| "The Builder agent defaults are unavailable.".to_string())?;
    let default_execution_target = match source.provider.as_str() {
        "codex" => AgentExecutionTarget::default(),
        "claude" => AgentExecutionTarget {
            provider_id: providers::ANTHROPIC_PROVIDER_ID.to_string(),
            connection_id: providers::CLAUDE_CLI_CONNECTION_ID.to_string(),
            model_policy: "auto".to_string(),
            model_id: None,
            reasoning_effort: None,
        },
        _ => return Err("The project agent provider is not supported.".to_string()),
    };
    Ok(AgentProfile {
        id: profile_id.to_string(),
        project_id: project_id.to_string(),
        role: "project-agent".to_string(),
        kind: "project-file".to_string(),
        state: agent_profiles::ACTIVE.to_string(),
        base_role: None,
        name: source.name,
        description: source.description,
        base_instructions: source.instructions.clone(),
        additional_instructions: String::new(),
        instructions: source.instructions,
        sandbox_mode: source.sandbox_mode,
        context_file_limit: defaults.context_file_limit,
        context_token_budget: defaults.context_token_budget,
        run_seconds: defaults.run_seconds,
        tool_call_limit: defaults.tool_call_limit,
        default_execution_target,
        is_default: false,
        revision: 1,
        created_at: "project-file".to_string(),
        updated_at: source.fingerprint,
    })
}

pub fn list_project_agent_profiles(
    project_id: &str,
    workspace_path: &str,
) -> Result<Vec<AgentProfile>, String> {
    let inventory = inspect(project_id, workspace_path, None)?;
    inventory
        .agents
        .into_iter()
        .filter(|agent| agent.valid && agent.scope == "project")
        .map(|agent| {
            project_agent_profile(
                project_id,
                workspace_path,
                &format!("{PROJECT_AGENT_PROFILE_PREFIX}{}", agent.path),
            )
        })
        .collect()
}

pub fn delete_project_agent(
    workspace_path: &str,
    relative_path: &str,
    backup_root: &Path,
) -> Result<ProjectSkillMutationResult, String> {
    let root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("Could not resolve the open project: {error}"))?;
    let relative = validate_relative_definition_path("agent", relative_path)?;
    let target = root.join(&relative);
    let metadata = fs::symlink_metadata(&target)
        .map_err(|error| format!("Could not inspect the project agent: {error}"))?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("Only a project-owned agent file can be deleted here.".to_string());
    }
    let canonical_target = fs::canonicalize(&target)
        .map_err(|error| format!("Could not resolve the project agent: {error}"))?;
    if !canonical_target.starts_with(&root) {
        return Err("The project agent resolves outside the open project.".to_string());
    }
    let contents = fs::read(&canonical_target)
        .map_err(|error| format!("Could not read the project agent: {error}"))?;
    let backup = backup_definition_file(&root, &canonical_target, backup_root, "delete-agent")?;
    fs::remove_file(&canonical_target)
        .map_err(|error| format!("Could not delete the project agent: {error}"))?;
    if canonical_target.exists() {
        return Err("The project agent still exists after deletion.".to_string());
    }
    Ok(ProjectSkillMutationResult {
        action: "deleted".to_string(),
        project_path: canonical_target.to_string_lossy().to_string(),
        global_path: None,
        backup_path: Some(backup.to_string_lossy().to_string()),
        fingerprint: fingerprint(&contents),
    })
}

pub fn inspect(
    project_id: &str,
    workspace_path: &str,
    agent_library_root: Option<&Path>,
) -> Result<ProjectSetupInventory, String> {
    let root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("Project setup could not open this folder: {error}"))?;
    let mut warnings = Vec::new();
    let mut truncated = false;

    let guidance_paths = find_guidance_files(&root, &mut truncated, &mut warnings);
    let guidance = guidance_paths
        .iter()
        .filter_map(|path| setup_guidance(&root, path, &mut warnings))
        .collect();
    let agents = inspect_agents(&root, agent_library_root, &mut warnings);
    let skills = inspect_skills(&root, &mut warnings);

    Ok(ProjectSetupInventory {
        project_id: project_id.to_string(),
        scanned_at: Utc::now().to_rfc3339(),
        guidance,
        agents,
        skills,
        warnings,
        truncated,
    })
}

fn find_guidance_files(
    root: &Path,
    truncated: &mut bool,
    warnings: &mut Vec<String>,
) -> Vec<PathBuf> {
    let mut matches = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0_usize)];
    let mut visited_entries = 0_usize;
    'scan: while let Some((directory, depth)) = stack.pop() {
        if matches.len() >= MAX_GUIDANCE_FILES {
            *truncated = true;
            break;
        }
        if depth > MAX_SCAN_DEPTH {
            *truncated = true;
            continue;
        }
        let entries = match sorted_entries(&directory) {
            Ok(entries) => entries,
            Err(error) => {
                *truncated = true;
                if warnings.len() < MAX_GUIDANCE_FILES {
                    warnings.push(format!(
                        "Could not scan {}: {error}",
                        relative_text(root, &directory)
                    ));
                }
                continue;
            }
        };
        let mut child_directories = Vec::new();
        for entry in entries {
            visited_entries += 1;
            if visited_entries > 4096 {
                *truncated = true;
                break 'scan;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let path = entry.path();
            if file_type.is_file()
                && matches!(entry.file_name().to_str(), Some("AGENTS.md" | "CLAUDE.md"))
            {
                matches.push(path);
                if matches.len() >= MAX_GUIDANCE_FILES {
                    *truncated = true;
                    break;
                }
            } else if file_type.is_dir() && !excluded_directory(&entry.file_name()) {
                child_directories.push(path);
            }
        }
        child_directories.reverse();
        stack.extend(child_directories.into_iter().map(|path| (path, depth + 1)));
    }

    matches.sort();
    matches
}

fn setup_guidance(
    root: &Path,
    path: &Path,
    warnings: &mut Vec<String>,
) -> Option<ProjectSetupFile> {
    let relative = relative_text(root, path);
    let (preview, preview_truncated) = match read_preview(path) {
        Ok(value) => value,
        Err(error) => {
            warnings.push(format!("Could not read {relative}: {error}"));
            return None;
        }
    };
    let scope = path.parent().unwrap_or(root);
    let description = if scope == root {
        "Instructions for the entire project".to_string()
    } else {
        format!("Instructions scoped to {}", relative_text(root, scope))
    };

    Some(ProjectSetupFile {
        id: format!("guidance:{relative}"),
        kind: "guidance".to_string(),
        name: relative.clone(),
        description,
        path: relative,
        content_preview: preview,
        preview_truncated,
        valid: true,
        metadata: Vec::new(),
        scope: "project".to_string(),
        editable: true,
        linked_source: None,
    })
}

fn project_definition_entries(
    root: &Path,
    relative: &str,
    warnings: &mut Vec<String>,
) -> Vec<fs::DirEntry> {
    let mut directory = root.to_path_buf();
    for part in Path::new(relative).components() {
        directory.push(part);
        match fs::symlink_metadata(&directory) {
            Ok(metadata) if metadata.is_dir() && !metadata.file_type().is_symlink() => {}
            Ok(_) => {
                warnings.push(format!(
                    "The definition folder {} is linked or is not a directory.",
                    relative_text(root, &directory)
                ));
                return Vec::new();
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
            Err(error) => {
                warnings.push(format!(
                    "Could not scan {}: {error}",
                    relative_text(root, &directory)
                ));
                return Vec::new();
            }
        }
    }
    match sorted_entries(&directory) {
        Ok(mut entries) => {
            if entries.len() > MAX_SUPPORT_FILES {
                warnings.push(format!("Scan incomplete for {relative}: too many entries."));
                entries.truncate(MAX_SUPPORT_FILES);
            }
            entries
        }
        Err(error) => {
            warnings.push(format!("Could not scan {relative}: {error}"));
            Vec::new()
        }
    }
}

pub(crate) fn inspect_updater_definitions(
    root: &Path,
    kind: &str,
    agent_library_root: &Path,
    warnings: &mut Vec<String>,
) -> Vec<ProjectSetupFile> {
    if kind == "agent" {
        inspect_agents(root, Some(agent_library_root), warnings)
    } else {
        inspect_skills(root, warnings)
    }
}

fn inspect_agents(
    root: &Path,
    agent_library_root: Option<&Path>,
    warnings: &mut Vec<String>,
) -> Vec<ProjectSetupFile> {
    let mut agents = Vec::new();
    for (provider, relative_directory, extension) in [
        ("Codex", ".codex/agents", "toml"),
        ("Claude", ".claude/agents", "md"),
    ] {
        for entry in project_definition_entries(root, relative_directory, warnings) {
            let Ok(entry_type) = entry.file_type() else {
                continue;
            };
            let logical_path = entry.path();
            if logical_path.extension().and_then(|value| value.to_str()) != Some(extension) {
                continue;
            }
            let (path, scope, editable, linked_source) = if entry_type.is_symlink() {
                let Ok(source) = fs::canonicalize(&logical_path) else {
                    warnings.push(format!(
                        "Could not resolve linked agent {}.",
                        relative_text(root, &logical_path)
                    ));
                    continue;
                };
                let Some(library_root) = agent_library_root else {
                    continue;
                };
                if !source.starts_with(library_root) || !source.is_file() {
                    warnings.push(format!(
                        "Ignored agent link outside the CNERD Agent Library: {}.",
                        relative_text(root, &logical_path)
                    ));
                    continue;
                }
                (
                    source.clone(),
                    "linked",
                    false,
                    Some(source.to_string_lossy().to_string()),
                )
            } else if entry_type.is_file() {
                (logical_path.clone(), "project", true, None)
            } else {
                continue;
            };
            let relative = relative_text(root, &logical_path);
            let (preview, preview_truncated) = match read_preview(&path) {
                Ok(value) => value,
                Err(error) => {
                    warnings.push(format!("Could not read {relative}: {error}"));
                    continue;
                }
            };
            let configured_name = if provider == "Codex" {
                toml_string(&preview, "name")
            } else {
                frontmatter_value(&preview, "name")
            };
            let configured_description = if provider == "Codex" {
                toml_string(&preview, "description")
            } else {
                frontmatter_value(&preview, "description")
            };
            let valid = if provider == "Codex" {
                configured_name.is_some()
                    && configured_description.is_some()
                    && toml_key_exists(&preview, "developer_instructions")
            } else {
                configured_description.is_some() && markdown_body_exists(&preview)
            };
            let name = configured_name.unwrap_or_else(|| {
                path.file_stem()
                    .and_then(|value| value.to_str())
                    .unwrap_or("Unnamed agent")
                    .to_string()
            });
            let description = configured_description.unwrap_or_else(|| {
                "This agent definition is missing a name or description.".to_string()
            });
            let mut metadata = vec![format!("Provider: {provider}")];
            if scope == "linked" {
                metadata.push("Linked CNERD Agent Library source · read-only".to_string());
            }
            if provider == "Codex" {
                metadata.extend(
                    [
                        ("Model", toml_string(&preview, "model")),
                        ("Reasoning", toml_string(&preview, "model_reasoning_effort")),
                        ("Sandbox", toml_string(&preview, "sandbox_mode")),
                    ]
                    .into_iter()
                    .filter_map(|(label, value)| value.map(|value| format!("{label}: {value}"))),
                );
            }
            if !valid {
                metadata.push("Missing required fields".to_string());
            }
            agents.push(ProjectSetupFile {
                id: format!("agent:{}", relative_text(root, &logical_path)),
                kind: "agent".to_string(),
                name,
                description,
                path: relative_text(root, &logical_path),
                content_preview: preview,
                preview_truncated,
                valid,
                metadata,
                scope: scope.to_string(),
                editable,
                linked_source,
            });
        }
    }
    agents.sort_by(|left, right| left.path.cmp(&right.path));
    agents
}

fn inspect_skills(root: &Path, warnings: &mut Vec<String>) -> Vec<ProjectSetupFile> {
    let mut skills = Vec::new();
    for (provider, relative_directory) in [
        ("Shared", ".agents/skills"),
        ("Codex", ".codex/skills"),
        ("Claude", ".claude/skills"),
    ] {
        for entry in project_definition_entries(root, relative_directory, warnings) {
            let Ok(entry_type) = entry.file_type() else {
                continue;
            };
            if entry_type.is_symlink() {
                let project_path = entry.path().join("SKILL.md");
                let relative = relative_text(root, &project_path);
                let linked_source = fs::canonicalize(entry.path()).ok();
                if let Some(source) = linked_source.as_ref().filter(|source| source.is_dir()) {
                    if let Some(skill) = setup_skill_file(
                        provider,
                        source,
                        &relative,
                        "linked",
                        false,
                        Some(source.to_string_lossy().to_string()),
                        warnings,
                    ) {
                        skills.push(skill);
                        continue;
                    }
                }
                skills.push(ProjectSetupFile {
                    id: format!("skill:{relative}"),
                    kind: "skill".to_string(),
                    name: entry.file_name().to_string_lossy().to_string(),
                    description: "This linked skill is broken or missing SKILL.md.".to_string(),
                    path: relative,
                    content_preview: String::new(),
                    preview_truncated: false,
                    valid: false,
                    metadata: vec![
                        format!("Provider: {provider}"),
                        "Linked skill needs attention".to_string(),
                    ],
                    scope: "linked".to_string(),
                    editable: false,
                    linked_source: linked_source.map(|path| path.to_string_lossy().to_string()),
                });
                continue;
            }
            if !entry_type.is_dir() {
                continue;
            }
            let path = entry.path().join("SKILL.md");
            let relative = relative_text(root, &path);
            let definition_metadata = fs::symlink_metadata(&path);
            if definition_metadata
                .as_ref()
                .is_ok_and(|metadata| metadata.file_type().is_symlink())
            {
                skills.push(ProjectSetupFile {
                    id: format!("skill:{relative}"),
                    kind: "skill".to_string(),
                    name: entry.file_name().to_string_lossy().to_string(),
                    description: "This skill bundle uses an unsupported symbolic-link definition."
                        .to_string(),
                    path: relative,
                    content_preview: String::new(),
                    preview_truncated: false,
                    valid: false,
                    metadata: vec![
                        format!("Provider: {provider}"),
                        "Symbolic links are not allowed".to_string(),
                    ],
                    scope: "project".to_string(),
                    editable: false,
                    linked_source: None,
                });
                continue;
            }
            if definition_metadata.is_err() {
                let lowercase_definition = entry.path().join("skill.md");
                let detail = if lowercase_definition.is_file() {
                    "Found skill.md; rename it to SKILL.md or create the supported definition."
                } else {
                    "This skill bundle is missing SKILL.md."
                };
                skills.push(ProjectSetupFile {
                    id: format!("skill:{relative}"),
                    kind: "skill".to_string(),
                    name: entry.file_name().to_string_lossy().to_string(),
                    description: detail.to_string(),
                    path: relative,
                    content_preview: String::new(),
                    preview_truncated: false,
                    valid: false,
                    metadata: vec![
                        format!("Provider: {provider}"),
                        "Needs setup: SKILL.md missing".to_string(),
                    ],
                    scope: "project".to_string(),
                    editable: true,
                    linked_source: None,
                });
                continue;
            }
            if let Some(skill) = setup_skill_file(
                provider,
                &entry.path(),
                &relative,
                "project",
                true,
                None,
                warnings,
            ) {
                skills.push(skill);
            }
        }
    }
    for skill in &mut skills {
        if skill.scope == "project" {
            if let Err(error) = crate::portable_skills::verify_project_skill(root, &skill.path) {
                skill.valid = false;
                skill
                    .metadata
                    .push(format!("Project skill needs attention: {error}"));
            }
        }
    }
    skills.sort_by(|left, right| left.path.cmp(&right.path));
    skills
}

#[allow(clippy::too_many_arguments)]
fn setup_skill_file(
    provider: &str,
    skill_root: &Path,
    project_relative: &str,
    scope: &str,
    editable: bool,
    linked_source: Option<String>,
    warnings: &mut Vec<String>,
) -> Option<ProjectSetupFile> {
    let definition = skill_root.join("SKILL.md");
    let definition_metadata = fs::symlink_metadata(&definition).ok()?;
    if definition_metadata.file_type().is_symlink() || !definition_metadata.is_file() {
        return None;
    }
    let (preview, preview_truncated) = match read_preview(&definition) {
        Ok(value) => value,
        Err(error) => {
            warnings.push(format!("Could not read {project_relative}: {error}"));
            return None;
        }
    };
    let configured_name = frontmatter_value(&preview, "name");
    let configured_description = frontmatter_value(&preview, "description");
    let bundle_check = skill_library::skill_bundle_fingerprint(skill_root);
    let valid =
        configured_description.is_some() && markdown_body_exists(&preview) && bundle_check.is_ok();
    let name = configured_name.unwrap_or_else(|| {
        skill_root
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("Unnamed skill")
            .to_string()
    });
    let description = configured_description
        .or_else(|| first_content_line(&preview))
        .unwrap_or_else(|| "This skill is missing a description.".to_string());
    let mut metadata = vec![format!("Provider: {provider}")];
    if scope == "linked" {
        metadata.push("Linked global source · read-only until copied".to_string());
    }
    for directory_name in ["scripts", "references", "assets"] {
        let count = count_support_files(&skill_root.join(directory_name));
        if count > 0 {
            metadata.push(format!("{directory_name}: {count}"));
        }
    }
    if !valid {
        metadata.push("Missing required frontmatter or incomplete skill bundle".to_string());
    }
    match bundle_check {
        Ok((hash, _, _)) => metadata.push(format!("Bundle fingerprint: {hash}")),
        Err(error) => metadata.push(format!("Bundle needs attention: {error}")),
    }
    Some(ProjectSetupFile {
        id: format!("skill:{project_relative}"),
        kind: "skill".to_string(),
        name,
        description,
        path: project_relative.to_string(),
        content_preview: preview,
        preview_truncated,
        valid,
        metadata,
        scope: scope.to_string(),
        editable,
        linked_source,
    })
}

fn definition_relative_path(kind: &str, provider: &str, name: &str) -> Result<PathBuf, String> {
    let relative = match (kind, provider) {
        ("agent", "codex") => PathBuf::from(".codex/agents").join(format!("{name}.toml")),
        ("agent", "claude") => PathBuf::from(".claude/agents").join(format!("{name}.md")),
        ("skill", "shared") => PathBuf::from(".agents/skills").join(name).join("SKILL.md"),
        ("skill", "codex") => PathBuf::from(".codex/skills").join(name).join("SKILL.md"),
        ("skill", "claude") => PathBuf::from(".claude/skills").join(name).join("SKILL.md"),
        ("agent", "shared") => {
            return Err("Choose Codex or Claude for a project agent.".to_string());
        }
        _ => return Err("Choose a supported definition type and provider.".to_string()),
    };
    Ok(relative)
}

fn starter_definition(
    kind: &str,
    provider: &str,
    name: &str,
    description: &str,
) -> Result<String, String> {
    let title = title_from_identifier(name);
    let quoted_description = quoted_value(description);
    match (kind, provider) {
        ("agent", "codex") => Ok(format!(
            "name = \"{name}\"\ndescription = {quoted_description}\ndeveloper_instructions = \"\"\"\n# Role\n\n{description}\n\n# Working approach\n\n- Inspect the relevant project context before acting.\n- Make focused, reviewable changes.\n- Verify the behavior you change and report remaining risks.\n\"\"\"\n"
        )),
        ("agent", "claude") => Ok(format!(
            "---\nname: {name}\ndescription: {quoted_description}\n---\n\n# {title}\n\n{description}\n\n## Working approach\n\n- Inspect the relevant project context before acting.\n- Make focused, reviewable changes.\n- Verify the behavior you change and report remaining risks.\n"
        )),
        ("skill", "shared" | "codex" | "claude") => Ok(format!(
            "---\nname: {name}\ndescription: {quoted_description}\n---\n\n# {title}\n\n## Purpose\n\n{description}\n\n## Workflow\n\n1. Inspect the relevant project context.\n2. Perform the smallest complete change.\n3. Verify the result and report any limitation.\n"
        )),
        _ => Err("Choose a supported definition type and provider.".to_string()),
    }
}

fn create_definition_file(
    workspace_path: &str,
    kind: &str,
    relative: &Path,
    contents: &str,
) -> Result<ProjectSkillMutationResult, String> {
    let root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("Could not resolve the open project: {error}"))?;
    let relative_text = relative.to_string_lossy().to_string();
    let relative = validate_relative_definition_path(kind, &relative_text)?;
    let provider = provider_for_definition(kind, &relative)?;
    validate_definition_contents(kind, provider, contents)?;
    let parent = relative
        .parent()
        .ok_or_else(|| "The project definition has no parent folder.".to_string())?;
    ensure_safe_project_directories(&root, parent)?;
    let target = root.join(&relative);
    if !target.starts_with(&root) {
        return Err("The project definition path is outside the open project.".to_string());
    }
    match fs::symlink_metadata(&target) {
        Ok(_) => return Err("A project definition already exists at this path.".to_string()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not inspect the project definition: {error}")),
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&target)
        .map_err(|error| format!("Could not create the project definition: {error}"))?;
    if let Err(error) = file.write_all(contents.as_bytes()) {
        let _ = fs::remove_file(&target);
        return Err(format!(
            "Could not populate the project definition: {error}"
        ));
    }
    Ok(ProjectSkillMutationResult {
        action: "created".to_string(),
        project_path: target.to_string_lossy().to_string(),
        global_path: None,
        backup_path: None,
        fingerprint: fingerprint(contents.as_bytes()),
    })
}

fn validate_identifier(name: &str) -> Result<(), String> {
    let valid = !name.is_empty()
        && name.len() <= 64
        && name
            .chars()
            .next()
            .is_some_and(|character| character.is_ascii_lowercase() || character.is_ascii_digit())
        && name.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || character == '-'
                || character == '_'
        });
    if valid {
        Ok(())
    } else {
        Err("Use 1–64 lowercase letters, numbers, hyphens, or underscores; start with a letter or number."
            .to_string())
    }
}

fn validate_relative_definition_path(kind: &str, relative_path: &str) -> Result<PathBuf, String> {
    let relative = Path::new(relative_path);
    if relative.is_absolute()
        || relative
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
    {
        return Err("The project definition path is not safe.".to_string());
    }
    let components = relative.components().collect::<Vec<_>>();
    let normal = |index: usize| {
        components
            .get(index)
            .and_then(|component| component.as_os_str().to_str())
    };
    let supported = match kind {
        "guidance" => {
            !components.is_empty()
                && matches!(
                    normal(components.len() - 1),
                    Some("AGENTS.md" | "CLAUDE.md")
                )
        }
        "agent" => {
            components.len() == 3
                && matches!(normal(0), Some(".codex" | ".claude"))
                && normal(1) == Some("agents")
                && normal(2).is_some_and(|name| {
                    (normal(0) == Some(".codex") && name.ends_with(".toml"))
                        || (normal(0) == Some(".claude") && name.ends_with(".md"))
                })
        }
        "skill" => {
            components.len() == 4
                && matches!(normal(0), Some(".agents" | ".codex" | ".claude"))
                && normal(1) == Some("skills")
                && normal(2).is_some_and(|name| !name.is_empty())
                && normal(3) == Some("SKILL.md")
        }
        _ => false,
    };
    if !supported {
        return Err(
            "Only supported project guidance, agent, and skill definitions can be managed here."
                .to_string(),
        );
    }
    Ok(relative.to_path_buf())
}

fn provider_for_definition<'a>(kind: &str, relative: &'a Path) -> Result<&'a str, String> {
    let namespace = relative
        .components()
        .next()
        .and_then(|component| component.as_os_str().to_str())
        .ok_or_else(|| "The project definition provider is missing.".to_string())?;
    match (kind, namespace) {
        ("guidance", _) => Ok("shared"),
        ("agent" | "skill", ".codex") => Ok("codex"),
        ("agent" | "skill", ".claude") => Ok("claude"),
        ("skill", ".agents") => Ok("shared"),
        _ => Err("The project definition provider is not supported.".to_string()),
    }
}

fn validate_definition_contents(kind: &str, provider: &str, contents: &str) -> Result<(), String> {
    if contents.len() > MAX_DEFINITION_BYTES {
        return Err(format!(
            "Keep project definitions under {} KB.",
            MAX_DEFINITION_BYTES / 1024
        ));
    }
    if contents.trim().is_empty() {
        return Err("The project definition cannot be empty.".to_string());
    }
    match kind {
        "guidance" => Ok(()),
        "agent" if provider == "codex" => {
            if toml_string(contents, "name").is_none()
                || toml_string(contents, "description").is_none()
                || !toml_key_exists(contents, "developer_instructions")
            {
                Err(
                    "A Codex agent needs name, description, and developer_instructions fields."
                        .to_string(),
                )
            } else {
                Ok(())
            }
        }
        "agent" | "skill" => {
            if frontmatter_value(contents, "description").is_none() {
                Err("Add a description to the YAML frontmatter before saving.".to_string())
            } else if !markdown_body_exists(contents) {
                Err("Add instructions below the YAML frontmatter before saving.".to_string())
            } else {
                Ok(())
            }
        }
        _ => Err("The project definition type is not supported.".to_string()),
    }
}

fn ensure_safe_project_directories(root: &Path, relative: &Path) -> Result<(), String> {
    let mut current = root.to_path_buf();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err("The project definition folder is not safe.".to_string());
        };
        current.push(name);
        match fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_dir() => {
                return Err("Project definition folders must be regular folders.".to_string());
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                fs::create_dir(&current).map_err(|error| {
                    format!("Could not create a project definition folder: {error}")
                })?;
            }
            Err(error) => {
                return Err(format!(
                    "Could not inspect a project definition folder: {error}"
                ));
            }
        }
        let canonical = fs::canonicalize(&current)
            .map_err(|error| format!("Could not resolve a project definition folder: {error}"))?;
        if !canonical.starts_with(root) {
            return Err(
                "A project definition folder resolves outside the open project.".to_string(),
            );
        }
    }
    Ok(())
}

fn backup_definition_file(
    root: &Path,
    target: &Path,
    backup_root: &Path,
    action: &str,
) -> Result<PathBuf, String> {
    let relative = target
        .strip_prefix(root)
        .map_err(|_| "The project definition could not be backed up safely.".to_string())?;
    let backup_set = backup_root.join("project-setup-backups").join(format!(
        "{}-{}-{}",
        action,
        Utc::now().format("%Y%m%dT%H%M%SZ"),
        Uuid::new_v4()
    ));
    let backup = backup_set.join(relative);
    fs::create_dir_all(
        backup
            .parent()
            .ok_or_else(|| "The backup path has no parent folder.".to_string())?,
    )
    .map_err(|error| format!("Could not create the project definition backup: {error}"))?;
    fs::copy(target, &backup).map_err(|error| {
        format!("The definition was not changed because backup failed: {error}")
    })?;
    let original = fs::read(target).map_err(|error| error.to_string())?;
    let copied = fs::read(&backup).map_err(|error| error.to_string())?;
    if original != copied {
        let _ = fs::remove_dir_all(&backup_set);
        return Err(
            "The definition was not changed because its backup did not verify.".to_string(),
        );
    }
    Ok(backup)
}

fn replace_definition_file(target: &Path, contents: &str) -> Result<(), String> {
    let parent = target
        .parent()
        .ok_or_else(|| "The project definition has no parent folder.".to_string())?;
    let temporary = parent.join(format!(".cnerd-edit-{}", Uuid::new_v4()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| format!("Could not prepare the edited definition: {error}"))?;
    if let Err(error) = file.write_all(contents.as_bytes()) {
        let _ = fs::remove_file(&temporary);
        return Err(format!("Could not write the edited definition: {error}"));
    }
    let rollback = parent.join(format!(".cnerd-original-{}", Uuid::new_v4()));
    fs::rename(target, &rollback).map_err(|error| {
        format!("Could not prepare the current definition for editing: {error}")
    })?;
    if let Err(error) = fs::rename(&temporary, target) {
        let _ = fs::rename(&rollback, target);
        let _ = fs::remove_file(&temporary);
        return Err(format!("Could not install the edited definition: {error}"));
    }
    fs::remove_file(&rollback).map_err(|error| {
        format!("The definition was saved, but its temporary original remains: {error}")
    })
}

fn title_from_identifier(name: &str) -> String {
    name.split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut characters = part.chars();
            characters
                .next()
                .map(|first| first.to_ascii_uppercase().to_string() + characters.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn quoted_value(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', " ")
    )
}

fn fingerprint(contents: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(contents);
    format!("{:x}", hasher.finalize())
}

fn read_preview(path: &Path) -> Result<(String, bool), String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|error| error.to_string())?
        .take(MAX_PREVIEW_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    let text = String::from_utf8(bytes).map_err(|_| "the file is not UTF-8 text".to_string())?;
    Ok((text, metadata.len() > MAX_PREVIEW_BYTES))
}

fn sorted_entries(path: &Path) -> Result<Vec<fs::DirEntry>, std::io::Error> {
    let mut entries = fs::read_dir(path)?
        .filter_map(Result::ok)
        .collect::<Vec<_>>();
    entries.sort_by_key(|entry| entry.file_name());
    Ok(entries)
}

fn relative_text(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn excluded_directory(name: &std::ffi::OsStr) -> bool {
    matches!(
        name.to_str(),
        Some(
            ".git"
                | ".cnerd"
                | "node_modules"
                | "target"
                | "dist"
                | "build"
                | ".next"
                | ".cache"
                | ".venv"
                | "__pycache__"
                | "coverage"
                | "vendor"
        )
    )
}

fn toml_key_exists(contents: &str, key: &str) -> bool {
    contents.lines().any(|line| {
        line.trim_start()
            .strip_prefix(key)
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    })
}

fn toml_string(contents: &str, key: &str) -> Option<String> {
    let raw = toml_raw_value(contents, key)?;
    if let Some(delimiter) = ["\"\"\"", "'''"]
        .into_iter()
        .find(|delimiter| raw.starts_with(delimiter))
    {
        let body = &raw[delimiter.len()..];
        let closing = body.find(delimiter)?;
        return Some(body[..closing].trim().to_string());
    }
    serde_json::from_str::<String>(raw)
        .ok()
        .or_else(|| strip_quoted(raw))
}

fn toml_raw_value<'a>(contents: &'a str, key: &str) -> Option<&'a str> {
    let mut offset = 0;
    for line in contents.split_inclusive('\n') {
        let line_without_newline = line.strip_suffix('\n').unwrap_or(line);
        let trimmed = line_without_newline.trim_start();
        let Some(rest) = trimmed.strip_prefix(key) else {
            offset += line.len();
            continue;
        };
        let Some(raw) = rest.trim_start().strip_prefix('=') else {
            offset += line.len();
            continue;
        };
        let raw = raw.trim_start();
        let value_start = offset + line_without_newline.find(raw)?;
        if let Some(delimiter) = ["\"\"\"", "'''"]
            .into_iter()
            .find(|delimiter| raw.starts_with(delimiter))
        {
            let after_open = value_start + delimiter.len();
            let closing = contents[after_open..].find(delimiter)? + after_open + delimiter.len();
            return Some(&contents[value_start..closing]);
        }
        return Some(contents[value_start..offset + line_without_newline.len()].trim());
    }
    None
}

use crate::metadata::frontmatter_value;

fn strip_quoted(value: &str) -> Option<String> {
    for quote in ['"', '\''] {
        if value.starts_with(quote) && value.ends_with(quote) && value.len() >= 2 {
            return Some(value[1..value.len() - 1].trim().to_string());
        }
    }
    None
}

fn first_content_line(contents: &str) -> Option<String> {
    contents.lines().find_map(|line| {
        let value = line
            .trim()
            .trim_start_matches('#')
            .trim_start_matches('-')
            .trim();
        (!value.is_empty() && value != "---" && !value.contains(':')).then(|| value.to_string())
    })
}

fn markdown_body_exists(contents: &str) -> bool {
    let mut lines = contents.lines();
    if lines.next().is_none_or(|line| line.trim() != "---") {
        return false;
    }
    let mut closed = false;
    for line in lines {
        if !closed {
            if line.trim() == "---" {
                closed = true;
            }
        } else if !line.trim().is_empty() {
            return true;
        }
    }
    false
}

fn markdown_body(contents: &str) -> Option<String> {
    let after_open = contents.strip_prefix("---\n")?;
    let frontmatter_end = after_open.find("\n---")?;
    let body = after_open[frontmatter_end + 4..].trim();
    (!body.is_empty()).then(|| body.to_string())
}

fn count_support_files(root: &Path) -> usize {
    let mut count = 0;
    let mut stack = vec![root.to_path_buf()];
    while let Some(directory) = stack.pop() {
        let Ok(entries) = sorted_entries(&directory) else {
            continue;
        };
        for entry in entries {
            if count >= MAX_SUPPORT_FILES {
                return count;
            }
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                stack.push(entry.path());
            } else if kind.is_file() {
                count += 1;
            }
        }
    }
    count
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_folded_frontmatter_descriptions() {
        let contents = "---\nname: ui-review\ndescription: >\n  Apply practical UI judgment whenever creating\n  or reviewing an interface.\n---\n# UI Review\n";
        assert_eq!(
            frontmatter_value(contents, "description").as_deref(),
            Some("Apply practical UI judgment whenever creating or reviewing an interface.")
        );
    }

    #[test]
    fn reads_complete_project_agent_source_before_library_transfer() {
        let root = std::env::temp_dir().join(format!("cnerd-agent-move-{}", Uuid::new_v4()));
        let agent = root.join(".codex/agents/release-reviewer.toml");
        fs::create_dir_all(agent.parent().expect("agent parent")).expect("create agent folder");
        fs::write(
            &agent,
            "name = \"Release Reviewer\"\ndescription = \"Review releases.\"\nmodel = \"gpt-5.6\"\ndeveloper_instructions = \"\"\"\nCheck every artifact.\nReport blockers.\n\"\"\"\nsandbox_mode = \"read-only\"\n",
        )
        .expect("write agent");

        let source = read_project_agent_source(
            root.to_str().expect("utf8 root"),
            ".codex/agents/release-reviewer.toml",
        )
        .expect("read project agent");
        assert_eq!(source.provider, "codex");
        assert_eq!(source.file_name, "release-reviewer.toml");
        assert_eq!(source.name, "Release Reviewer");
        assert_eq!(source.description, "Review releases.");
        assert_eq!(
            source.instructions,
            "Check every artifact.\nReport blockers."
        );
        assert_eq!(source.sandbox_mode, "read-only");
        assert!(source.contents.contains("model = \"gpt-5.6\""));
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn exposes_project_owned_agents_as_launchable_provider_bound_profiles() {
        let root = std::env::temp_dir().join(format!("cnerd-agent-profile-{}", Uuid::new_v4()));
        let codex_agent = root.join(".codex/agents/release-reviewer.toml");
        let claude_agent = root.join(".claude/agents/docs-reviewer.md");
        fs::create_dir_all(codex_agent.parent().expect("codex parent"))
            .expect("create codex folder");
        fs::create_dir_all(claude_agent.parent().expect("claude parent"))
            .expect("create claude folder");
        fs::write(
            &codex_agent,
            "name = \"Release Reviewer\"\ndescription = \"Review releases.\"\ndeveloper_instructions = \"Check artifacts.\"\n",
        )
        .expect("write codex agent");
        fs::write(
            &claude_agent,
            "---\nname: Docs Reviewer\ndescription: Review documentation.\n---\n\nCheck documentation.\n",
        )
        .expect("write claude agent");

        let profiles =
            list_project_agent_profiles("fixture", root.to_str().expect("utf8 fixture path"))
                .expect("list project profiles");
        assert_eq!(profiles.len(), 2);
        let codex = profiles
            .iter()
            .find(|profile| profile.name == "Release Reviewer")
            .expect("codex profile");
        assert_eq!(codex.kind, "project-file");
        assert_eq!(codex.sandbox_mode, "read-only");
        assert_eq!(codex.default_execution_target.provider_id, "codex");
        assert!(codex.id.starts_with(PROJECT_AGENT_PROFILE_PREFIX));
        let claude = profiles
            .iter()
            .find(|profile| profile.name == "Docs Reviewer")
            .expect("claude profile");
        assert_eq!(claude.default_execution_target.provider_id, "anthropic");
        assert_eq!(claude.default_execution_target.connection_id, "claude-cli");

        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn deleting_project_agent_creates_verified_backup() {
        let root = std::env::temp_dir().join(format!("cnerd-agent-delete-{}", Uuid::new_v4()));
        let project = root.join("project");
        let backups = root.join("backups");
        let agent = project.join(".claude/agents/tester.md");
        fs::create_dir_all(agent.parent().expect("agent parent")).expect("create agent folder");
        let contents = "---\nname: tester\ndescription: Test the project.\n---\n\n# Tester\n\nRun focused tests.\n";
        fs::write(&agent, contents).expect("write agent");

        let result = delete_project_agent(
            project.to_str().expect("utf8 project"),
            ".claude/agents/tester.md",
            &backups,
        )
        .expect("delete agent");
        assert_eq!(result.action, "deleted");
        assert!(!agent.exists());
        let backup = result.backup_path.expect("backup path");
        assert_eq!(fs::read_to_string(backup).expect("read backup"), contents);
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn inventories_project_guidance_agents_and_skills() {
        let root = std::env::temp_dir().join(format!("cnerd-setup-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("packages/client")).expect("create nested folder");
        fs::create_dir_all(root.join(".codex/agents")).expect("create agents folder");
        fs::create_dir_all(root.join(".agents/skills/release/scripts"))
            .expect("create skill folder");
        fs::write(
            root.join("AGENTS.md"),
            "# Project rules\nKeep builds local.\n",
        )
        .expect("write root guidance");
        fs::write(
            root.join("packages/client/AGENTS.md"),
            "# Client rules\nTest the UI.\n",
        )
        .expect("write nested guidance");
        fs::write(
            root.join(".codex/agents/reviewer.toml"),
            "name = \"reviewer\"\ndescription = \"Review code.\"\nsandbox_mode = \"read-only\"\ndeveloper_instructions = \"Find risks.\"\n",
        )
        .expect("write agent");
        fs::write(
            root.join(".agents/skills/release/SKILL.md"),
            "---\nname: release\ndescription: Prepare a verified release.\n---\n# Release\n",
        )
        .expect("write skill");
        fs::write(
            root.join(".agents/skills/release/scripts/check.sh"),
            "exit 0\n",
        )
        .expect("write support script");

        let inventory = inspect("fixture", root.to_str().expect("utf8 fixture path"), None)
            .expect("inspect project setup");
        assert_eq!(inventory.guidance.len(), 2);
        assert_eq!(inventory.agents.len(), 1);
        assert_eq!(inventory.agents[0].name, "reviewer");
        assert!(inventory.agents[0].valid);
        assert_eq!(inventory.skills.len(), 1);
        assert!(
            inventory.skills[0]
                .metadata
                .iter()
                .any(|value| value == "scripts: 1")
        );

        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn creates_starter_guidance_once_without_overwriting_project_rules() {
        let root = std::env::temp_dir().join(format!("cnerd-guidance-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create project fixture");

        assert!(
            ensure_root_guidance(root.to_str().expect("utf8 fixture path"))
                .expect("create starter guidance")
        );
        let starter = fs::read_to_string(root.join("AGENTS.md")).expect("read starter guidance");
        assert!(starter.contains("# Project Agent Instructions"));
        fs::write(root.join("AGENTS.md"), "# Custom project rules\n").expect("replace guidance");
        assert!(
            !ensure_root_guidance(root.to_str().expect("utf8 fixture path"))
                .expect("preserve existing guidance")
        );
        assert_eq!(
            fs::read_to_string(root.join("AGENTS.md")).expect("read custom guidance"),
            "# Custom project rules\n"
        );

        fs::remove_dir_all(root).expect("remove fixture folder");
    }

    #[test]
    fn surfaces_and_repairs_an_incomplete_skill_bundle() {
        let root = std::env::temp_dir().join(format!("cnerd-incomplete-{}", Uuid::new_v4()));
        let backups = std::env::temp_dir().join(format!("cnerd-backups-{}", Uuid::new_v4()));
        fs::create_dir_all(root.join(".agents/skills/common-sense-ui"))
            .expect("create incomplete skill");

        let inventory = inspect("fixture", root.to_str().expect("utf8 fixture path"), None)
            .expect("inspect incomplete bundle");
        assert_eq!(inventory.skills.len(), 1);
        assert!(!inventory.skills[0].valid);
        assert_eq!(
            inventory.skills[0].path,
            ".agents/skills/common-sense-ui/SKILL.md"
        );

        let repaired = save_definition(
            root.to_str().expect("utf8 fixture path"),
            "skill",
            ".agents/skills/common-sense-ui/SKILL.md",
            "---\nname: common-sense-ui\ndescription: Apply practical UI judgment.\n---\n# Common Sense UI\n\nReview the interface.\n",
            &backups,
        )
        .expect("repair incomplete bundle");
        assert_eq!(repaired.action, "created");
        assert!(repaired.backup_path.is_none());
        assert!(
            root.join(".agents/skills/common-sense-ui/SKILL.md")
                .is_file()
        );

        fs::remove_dir_all(root).expect("remove fixture folder");
        if backups.exists() {
            fs::remove_dir_all(backups).expect("remove backups fixture");
        }
    }

    #[test]
    fn creates_and_safely_edits_project_agents() {
        let root = std::env::temp_dir().join(format!("cnerd-agent-{}", Uuid::new_v4()));
        let backups = std::env::temp_dir().join(format!("cnerd-agent-backups-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create project fixture");

        let created = create_definition(
            root.to_str().expect("utf8 fixture path"),
            "agent",
            "codex",
            "release-reviewer",
            "Review release readiness for this project.",
        )
        .expect("create agent");
        assert_eq!(created.action, "created");
        assert!(root.join(".codex/agents/release-reviewer.toml").is_file());

        let saved = save_definition(
            root.to_str().expect("utf8 fixture path"),
            "agent",
            ".codex/agents/release-reviewer.toml",
            "name = \"release-reviewer\"\ndescription = \"Review a verified release.\"\ndeveloper_instructions = \"Check tests and packaging.\"\n",
            &backups,
        )
        .expect("edit agent");
        assert_eq!(saved.action, "saved");
        assert!(Path::new(saved.backup_path.as_deref().expect("backup path")).is_file());

        fs::remove_dir_all(root).expect("remove fixture folder");
        fs::remove_dir_all(backups).expect("remove backups fixture");
    }

    #[cfg(unix)]
    #[test]
    fn inventories_a_linked_global_skill_without_making_it_editable() {
        use std::os::unix::fs::symlink;

        let root = std::env::temp_dir().join(format!("cnerd-linked-{}", Uuid::new_v4()));
        let source = std::env::temp_dir().join(format!("cnerd-source-{}", Uuid::new_v4()));
        fs::create_dir_all(root.join(".agents/skills")).expect("create project skill parent");
        fs::create_dir_all(&source).expect("create global skill source");
        fs::write(
            source.join("SKILL.md"),
            "---\nname: linked-review\ndescription: Review linked project work.\n---\n# Linked Review\n",
        )
        .expect("write linked skill");
        symlink(&source, root.join(".agents/skills/linked-review"))
            .expect("link global skill into project");

        let inventory = inspect("fixture", root.to_str().expect("utf8 fixture path"), None)
            .expect("inspect linked skill");
        assert_eq!(inventory.skills.len(), 1);
        assert_eq!(inventory.skills[0].scope, "linked");
        assert!(!inventory.skills[0].editable);
        assert_eq!(
            inventory.skills[0].linked_source.as_deref(),
            Some(
                fs::canonicalize(&source)
                    .expect("canonical source")
                    .to_string_lossy()
                    .as_ref()
            )
        );

        fs::remove_dir_all(root).expect("remove project fixture");
        fs::remove_dir_all(source).expect("remove source fixture");
    }

    #[cfg(unix)]
    #[test]
    fn inventories_a_managed_agent_link_without_making_it_editable() {
        use std::os::unix::fs::symlink;

        let root = std::env::temp_dir().join(format!("cnerd-linked-agent-{}", Uuid::new_v4()));
        let managed = std::env::temp_dir().join(format!("cnerd-agent-library-{}", Uuid::new_v4()));
        fs::create_dir_all(root.join(".codex/agents")).expect("create project agent parent");
        fs::create_dir_all(&managed).expect("create managed agent source");
        let source = managed.join("cnerd-reviewer.toml");
        fs::write(
            &source,
            "name = \"Release Reviewer\"\ndescription = \"Review releases.\"\ndeveloper_instructions = \"Check the release.\"\n",
        )
        .expect("write managed agent");
        symlink(&source, root.join(".codex/agents/cnerd-reviewer.toml"))
            .expect("link managed agent into project");

        let managed = fs::canonicalize(&managed).expect("canonical managed root");
        let inventory = inspect(
            "fixture",
            root.to_str().expect("utf8 fixture path"),
            Some(&managed),
        )
        .expect("inspect linked agent");
        assert_eq!(inventory.agents.len(), 1);
        assert_eq!(inventory.agents[0].name, "Release Reviewer");
        assert_eq!(inventory.agents[0].scope, "linked");
        assert!(!inventory.agents[0].editable);
        assert_eq!(
            inventory.agents[0].linked_source.as_deref(),
            Some(
                fs::canonicalize(&source)
                    .expect("canonical source")
                    .to_string_lossy()
                    .as_ref()
            )
        );

        fs::remove_dir_all(root).expect("remove project fixture");
        fs::remove_dir_all(managed).expect("remove managed fixture");
    }

    #[cfg(unix)]
    #[test]
    fn inventories_a_preserved_provider_agent_under_the_library_root() {
        use std::os::unix::fs::symlink;

        let root = std::env::temp_dir().join(format!("cnerd-linked-claude-{}", Uuid::new_v4()));
        let library = std::env::temp_dir().join(format!("cnerd-agent-library-{}", Uuid::new_v4()));
        let package = library.join("sources/cnerd-fixture");
        fs::create_dir_all(root.join(".claude/agents")).expect("create project agent parent");
        fs::create_dir_all(&package).expect("create preserved source package");
        let source = package.join("release-reviewer.md");
        fs::write(
            &source,
            "---\nname: release-reviewer\ndescription: Review releases.\n---\n\n# Release Reviewer\n\nCheck the release.\n",
        )
        .expect("write preserved agent");
        symlink(&source, root.join(".claude/agents/release-reviewer.md"))
            .expect("link preserved agent into project");

        let library = fs::canonicalize(&library).expect("canonical library root");
        let inventory = inspect(
            "fixture",
            root.to_str().expect("utf8 fixture path"),
            Some(&library),
        )
        .expect("inspect preserved linked agent");
        assert_eq!(inventory.agents.len(), 1);
        assert_eq!(inventory.agents[0].scope, "linked");
        assert!(!inventory.agents[0].editable);
        assert_eq!(
            inventory.agents[0].path,
            ".claude/agents/release-reviewer.md"
        );

        fs::remove_dir_all(root).expect("remove project fixture");
        fs::remove_dir_all(library).expect("remove library fixture");
    }
}
