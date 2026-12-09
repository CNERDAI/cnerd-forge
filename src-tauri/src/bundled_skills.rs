use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::{
    core::{AvailableSkillSnapshot, BundledSkill, ProjectSkillMutationResult, SkillCatalogEntry},
    skill_library,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SkillDefinition {
    id: String,
    name: String,
    display_name: String,
    description: String,
    license: String,
    source: String,
    version: String,
    core: bool,
    #[serde(default)]
    opt_in_only: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SkillCatalogManifest {
    schema_version: u32,
    skills: Vec<SkillDefinition>,
}

/// Resolve retired catalog IDs without duplicating discoverable skills.
pub fn canonical_skill_id(id: &str) -> &str {
    match id {
        "cnerd:skill:operation-integrity" => "cnerd:skill:operational-integrity",
        _ => id,
    }
}

fn manifest() -> Result<SkillCatalogManifest, String> {
    let manifest: SkillCatalogManifest =
        serde_json::from_str(include_str!("../resources/skills/catalog.json"))
            .map_err(|error| format!("The bundled skill catalog is invalid: {error}"))?;
    if manifest.schema_version != 1 {
        return Err("The bundled skill catalog uses an unsupported schema version.".to_string());
    }
    Ok(manifest)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceLock {
    schema_version: u32,
    entries: Vec<SourceLockEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SourceLockEntry {
    definition_kind: String,
    provider: String,
    destination: String,
    source_type: String,
    #[serde(default, alias = "source")]
    source_url: String,
    source_path: String,
    version: String,
    fingerprint: String,
    license: String,
    resolved_commit: Option<String>,
}

pub struct PortableSourceRecord<'a> {
    pub definition_kind: &'a str,
    pub provider: &'a str,
    pub destination: &'a str,
    pub source_type: &'a str,
    pub source_url: &'a str,
    pub source_path: &'a str,
    pub version: &'a str,
    pub fingerprint: &'a str,
    pub license: &'a str,
    pub resolved_commit: Option<&'a str>,
}

pub fn bundled_root(app: &AppHandle) -> Result<PathBuf, String> {
    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|error| format!("CNERD resources could not be located: {error}"))?;
    let candidates = [
        resource_dir.join("resources").join("skills"),
        resource_dir.join("skills"),
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("skills"),
    ];
    candidates
        .into_iter()
        .find(|path| {
            manifest().is_ok_and(|catalog| {
                catalog
                    .skills
                    .iter()
                    .all(|skill| path.join(&skill.name).join("SKILL.md").is_file())
            })
        })
        .ok_or_else(|| {
            "The bundled CNERD skills are missing from this application build.".to_string()
        })
}

#[cfg(windows)]
pub fn core_root(app: &AppHandle, app_data_root: &Path) -> Result<PathBuf, String> {
    let root = app_data_root.join(format!("core-skills-{}", env!("CARGO_PKG_VERSION")));
    prepare_runtime_copies(&bundled_root(app)?, &root, false)?;
    Ok(root)
}

#[cfg(unix)]
pub fn core_root(app: &AppHandle, app_data_root: &Path) -> Result<PathBuf, String> {
    runtime_root(app, app_data_root)
}

pub fn legacy_root(app: &AppHandle, app_data_root: &Path) -> Result<PathBuf, String> {
    let root = app_data_root.join(format!("legacy-skills-{}", env!("CARGO_PKG_VERSION")));
    prepare_runtime_copies(&bundled_root(app)?, &root, true)?;
    Ok(root)
}

// Versioned copies keep both runtime scopes independent of symlink privileges.
// Existing unexpected content is preserved and reported, never overwritten.
fn prepare_runtime_copies(bundled: &Path, root: &Path, legacy: bool) -> Result<(), String> {
    fs::create_dir_all(root)
        .map_err(|error| format!("Could not prepare runtime skills: {error}"))?;
    for skill in runtime_definitions(legacy)? {
        let source = bundled.join(&skill.name);
        let destination = root.join(&skill.name);
        let expected = skill_library::skill_bundle_fingerprint(&source)?;
        match fs::symlink_metadata(&destination) {
            Ok(metadata)
                if !metadata.file_type().is_symlink()
                    && skill_library::skill_bundle_fingerprint(&destination)? == expected =>
            {
                continue;
            }
            Ok(_) => {
                return Err(format!(
                    "The runtime skill path {} contains unexpected content; it was preserved.",
                    destination.display()
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Could not inspect runtime skills: {error}")),
        }
        let stage = root.join(format!(".stage-{}", uuid::Uuid::new_v4()));
        skill_library::copy_directory(&source, &stage)?;
        if skill_library::skill_bundle_fingerprint(&stage)? != expected {
            return Err("The staged runtime skill did not match its source.".to_string());
        }
        fs::rename(&stage, &destination)
            .map_err(|error| format!("Could not install the runtime skill copy: {error}"))?;
    }
    Ok(())
}

fn runtime_definitions(legacy: bool) -> Result<Vec<SkillDefinition>, String> {
    Ok(manifest()?
        .skills
        .into_iter()
        .filter(|skill| {
            if legacy {
                !skill.opt_in_only
            } else {
                skill.core
            }
        })
        .collect())
}

#[cfg(unix)]
fn runtime_root(app: &AppHandle, app_data_root: &Path) -> Result<PathBuf, String> {
    let bundled = bundled_root(app)?;
    let root = app_data_root.join("core-skills");
    fs::create_dir_all(&root)
        .map_err(|error| format!("The CNERD Core skill folder could not be created: {error}"))?;
    // Retire only our old managed link, never a user-owned file or directory.
    let retired = root.join("operation-integrity");
    if fs::read_link(&retired).ok().as_deref()
        == Some(bundled.join("operation-integrity").as_path())
    {
        fs::remove_file(&retired).map_err(|error| {
            format!("The retired Core skill link could not be removed: {error}")
        })?;
    }
    for skill in runtime_definitions(false)? {
        let source = bundled.join(&skill.name);
        let destination = root.join(&skill.name);
        let already_correct = fs::canonicalize(&destination).ok() == fs::canonicalize(&source).ok();
        if already_correct {
            continue;
        }
        match fs::symlink_metadata(&destination) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                fs::remove_file(&destination).map_err(|error| {
                    format!("The stale CNERD Core skill link could not be replaced: {error}")
                })?;
            }
            Ok(_) => {
                return Err(format!(
                    "The CNERD Core skill path {} is occupied by a non-managed item.",
                    destination.display()
                ));
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!(
                    "The CNERD Core skill path could not be checked: {error}"
                ));
            }
        }
        create_core_skill_link(&source, &destination)?;
    }
    Ok(root)
}

#[cfg(unix)]
fn create_core_skill_link(source: &Path, destination: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(source, destination)
        .map_err(|error| format!("The CNERD Core skill link could not be created: {error}"))
}

pub fn available_snapshots(app: &AppHandle) -> Result<Vec<AvailableSkillSnapshot>, String> {
    let root = bundled_root(app)?;
    runtime_definitions(true)?
        .into_iter()
        .map(|skill| {
            let (fingerprint, _, _) =
                skill_library::skill_bundle_fingerprint(&root.join(&skill.name))?;
            Ok(AvailableSkillSnapshot {
                name: skill.name.clone(),
                description: skill.description,
                version: skill.version,
                fingerprint,
                source: root
                    .join(&skill.name)
                    .join("SKILL.md")
                    .to_string_lossy()
                    .into_owned(),
            })
        })
        .collect()
}

pub fn core_snapshots(app: &AppHandle) -> Result<Vec<AvailableSkillSnapshot>, String> {
    let root = bundled_root(app)?;
    manifest()?
        .skills
        .into_iter()
        .filter(|skill| skill.core)
        .map(|skill| {
            let (fingerprint, _, _) =
                skill_library::skill_bundle_fingerprint(&root.join(&skill.name))?;
            Ok(AvailableSkillSnapshot {
                name: skill.name.clone(),
                description: skill.description,
                version: skill.version,
                fingerprint,
                source: root
                    .join(&skill.name)
                    .join("SKILL.md")
                    .to_string_lossy()
                    .into_owned(),
            })
        })
        .collect()
}

pub fn skill_catalog(app: &AppHandle) -> Result<Vec<SkillCatalogEntry>, String> {
    let root = bundled_root(app)?;
    manifest()?
        .skills
        .into_iter()
        .map(|skill| {
            let source_path = root.join(&skill.name);
            let (fingerprint, _, _) = skill_library::skill_bundle_fingerprint(&source_path)?;
            Ok(SkillCatalogEntry {
                id: skill.id,
                name: skill.name,
                display_name: skill.display_name,
                description: skill.description,
                source_kind: "bundled".to_string(),
                source_path: source_path.to_string_lossy().to_string(),
                fingerprint,
                version: skill.version,
                core: skill.core,
                state: "active".to_string(),
            })
        })
        .collect()
}

pub fn list(app: &AppHandle, workspace_path: &str) -> Result<Vec<BundledSkill>, String> {
    let root = bundled_root(app)?;
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let source_lock = read_source_lock(&project_root)?;
    manifest()?
        .skills
        .into_iter()
        .map(|skill| {
            let source = root.join(&skill.name);
            let (fingerprint, _, _) = skill_library::skill_bundle_fingerprint(&source)?;
            let destination_relative = PathBuf::from(".agents").join("skills").join(&skill.name);
            let destination = project_root.join(&destination_relative);
            let installed_state = match fs::symlink_metadata(&destination) {
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => "missing",
                Err(_) => "modified",
                Ok(metadata) if metadata.file_type().is_symlink() => "modified",
                Ok(_) => match skill_library::skill_bundle_fingerprint(&destination) {
                    Ok((installed, _, _)) => copy_state(
                        &fingerprint,
                        &installed,
                        source_lock.as_ref().and_then(|lock| {
                            lock.entries
                                .iter()
                                .find(|entry| {
                                    entry.destination
                                        == destination_relative.to_string_lossy().replace('\\', "/")
                                })
                                .map(|entry| entry.fingerprint.as_str())
                        }),
                    ),
                    _ => "modified",
                },
            };
            Ok(BundledSkill {
                name: skill.name,
                display_name: skill.display_name,
                description: skill.description,
                version: skill.version,
                core: skill.core,
                fingerprint,
                license: skill.license,
                opt_in_only: skill.opt_in_only,
                source: skill.source,
                installed_state: installed_state.to_string(),
                destination_path: destination_relative.to_string_lossy().replace('\\', "/"),
            })
        })
        .collect()
}

fn read_source_lock(project_root: &Path) -> Result<Option<SourceLock>, String> {
    let lock_path = project_root.join(".cnerd").join("sources.lock.json");
    let contents = match fs::read_to_string(&lock_path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("The CNERD source lock could not be read: {error}")),
    };
    let lock: SourceLock = serde_json::from_str(&contents)
        .map_err(|error| format!("The existing CNERD source lock is invalid: {error}"))?;
    if lock.schema_version != 1 {
        return Err(
            "This project's CNERD source lock uses an unsupported schema version.".to_string(),
        );
    }
    Ok(Some(lock))
}

fn copy_state(
    source_fingerprint: &str,
    project_fingerprint: &str,
    recorded_source_fingerprint: Option<&str>,
) -> &'static str {
    if source_fingerprint == project_fingerprint {
        "exact"
    } else if recorded_source_fingerprint == Some(project_fingerprint) {
        "update-available"
    } else {
        "modified"
    }
}

pub fn install(
    app: &AppHandle,
    app_data_root: &Path,
    workspace_path: &str,
    skill_name: &str,
    expected_fingerprint: &str,
    replace: bool,
) -> Result<ProjectSkillMutationResult, String> {
    let definition = portable_definition(skill_name)?;
    let root = bundled_root(app)?;
    let result = skill_library::install_portable_skill(
        &root.join(skill_name),
        workspace_path,
        skill_name,
        expected_fingerprint,
        replace,
        app_data_root,
    )?;
    update_source_lock(workspace_path, &definition, &result.fingerprint)?;
    Ok(result)
}

pub fn remove(
    app: &AppHandle,
    app_data_root: &Path,
    workspace_path: &str,
    skill_name: &str,
    expected_fingerprint: &str,
) -> Result<ProjectSkillMutationResult, String> {
    let _definition = portable_definition(skill_name)?;
    let source = bundled_root(app)?.join(skill_name);
    let (source_fingerprint, _, _) = skill_library::skill_bundle_fingerprint(&source)?;
    if source_fingerprint != expected_fingerprint {
        return Err(
            "The bundled skill changed after it was reviewed. Reload and try again.".to_string(),
        );
    }

    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let relative_definition = PathBuf::from(".agents")
        .join("skills")
        .join(skill_name)
        .join("SKILL.md");
    let project_definition = project_root.join(&relative_definition);
    let project_skill_root = project_definition
        .parent()
        .ok_or_else(|| "The bundled skill destination is invalid.".to_string())?;

    let result = match fs::symlink_metadata(project_skill_root) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => ProjectSkillMutationResult {
            action: "deleted".to_string(),
            project_path: project_definition.to_string_lossy().to_string(),
            global_path: None,
            backup_path: None,
            fingerprint: source_fingerprint,
        },
        Err(error) => {
            return Err(format!(
                "The optional project skill could not be inspected: {error}"
            ));
        }
        Ok(_) => skill_library::delete_project_skill(
            workspace_path,
            &relative_definition.to_string_lossy(),
            app_data_root,
        )?,
    };
    remove_portable_skill_source(workspace_path, skill_name)?;
    Ok(result)
}

fn portable_definition(skill_name: &str) -> Result<SkillDefinition, String> {
    manifest()?
        .skills
        .into_iter()
        .find(|skill| skill.name == skill_name)
        .ok_or_else(|| "Choose one of the CNERD bundled skills.".to_string())
}

fn update_source_lock(
    workspace_path: &str,
    definition: &SkillDefinition,
    fingerprint: &str,
) -> Result<(), String> {
    let destination = format!(".agents/skills/{}", definition.name);
    record_portable_source(
        workspace_path,
        PortableSourceRecord {
            definition_kind: "skill",
            provider: "shared",
            destination: &destination,
            source_type: "cnerd-bundled",
            source_url: if definition.source.starts_with("https://") {
                &definition.source
            } else {
                ""
            },
            source_path: &definition.name,
            version: &definition.version,
            fingerprint,
            license: &definition.license,
            resolved_commit: None,
        },
    )
}

pub fn record_portable_source(
    workspace_path: &str,
    record: PortableSourceRecord<'_>,
) -> Result<(), String> {
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let lock_directory = project_root.join(".cnerd");
    fs::create_dir_all(&lock_directory)
        .map_err(|error| format!("The CNERD provenance folder could not be created: {error}"))?;
    let lock_path = lock_directory.join("sources.lock.json");
    let mut lock = match fs::read_to_string(&lock_path) {
        Ok(contents) => serde_json::from_str::<SourceLock>(&contents)
            .map_err(|error| format!("The existing CNERD source lock is invalid: {error}"))?,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => SourceLock {
            schema_version: 1,
            entries: Vec::new(),
        },
        Err(error) => return Err(format!("The CNERD source lock could not be read: {error}")),
    };
    if lock.schema_version != 1 {
        return Err(
            "This project's CNERD source lock uses an unsupported schema version.".to_string(),
        );
    }
    lock.entries
        .retain(|entry| entry.destination != record.destination);
    lock.entries.push(SourceLockEntry {
        definition_kind: record.definition_kind.to_string(),
        provider: record.provider.to_string(),
        destination: record.destination.to_string(),
        source_type: record.source_type.to_string(),
        source_url: record.source_url.to_string(),
        source_path: record.source_path.to_string(),
        version: record.version.to_string(),
        fingerprint: record.fingerprint.to_string(),
        license: record.license.to_string(),
        resolved_commit: record.resolved_commit.map(str::to_string),
    });
    lock.entries
        .sort_by(|left, right| left.destination.cmp(&right.destination));
    let encoded = serde_json::to_string_pretty(&lock)
        .map_err(|error| format!("The CNERD source lock could not be encoded: {error}"))?;
    let temporary = lock_directory.join("sources.lock.json.cnerd-tmp");
    fs::write(&temporary, format!("{encoded}\n"))
        .map_err(|error| format!("The CNERD source lock could not be written: {error}"))?;
    fs::rename(&temporary, &lock_path)
        .map_err(|error| format!("The CNERD source lock could not be replaced: {error}"))?;
    Ok(())
}

pub fn remove_portable_skill_source(workspace_path: &str, skill_name: &str) -> Result<(), String> {
    remove_portable_source(workspace_path, &format!(".agents/skills/{skill_name}"))
}

pub fn remove_portable_source(workspace_path: &str, destination: &str) -> Result<(), String> {
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let lock_path = project_root.join(".cnerd").join("sources.lock.json");
    let contents = match fs::read_to_string(&lock_path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("The CNERD source lock could not be read: {error}")),
    };
    let mut lock: SourceLock = serde_json::from_str(&contents)
        .map_err(|error| format!("The existing CNERD source lock is invalid: {error}"))?;
    lock.entries
        .retain(|entry| entry.destination != destination);
    let encoded = serde_json::to_string_pretty(&lock)
        .map_err(|error| format!("The CNERD source lock could not be encoded: {error}"))?;
    fs::write(&lock_path, format!("{encoded}\n"))
        .map_err(|error| format!("The CNERD source lock could not be updated: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn github_record<'a>(destination: &'a str, fingerprint: &'a str) -> PortableSourceRecord<'a> {
        PortableSourceRecord {
            definition_kind: "skill",
            provider: "shared",
            destination,
            source_type: "github-public",
            source_url: "https://github.com/example/tools",
            source_path: "skills/demo",
            version: "0123456789012345678901234567890123456789",
            fingerprint,
            license: "MIT",
            resolved_commit: Some("0123456789012345678901234567890123456789"),
        }
    }

    #[test]
    fn legacy_runtime_copies_are_filtered_verified_and_preserve_unexpected_content() {
        let fixture = std::env::temp_dir().join(format!("cnerd-legacy-{}", Uuid::new_v4()));
        let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/skills");
        prepare_runtime_copies(&bundled, &fixture, true).unwrap();
        prepare_runtime_copies(&bundled, &fixture, true).unwrap();
        assert!(!fixture.join("design-taste-frontend").exists());
        assert!(!fixture.join("reverse-engineer-anything").exists());
        for skill in runtime_definitions(true).unwrap() {
            let target = fixture.join(&skill.name);
            assert!(
                !fs::symlink_metadata(&target)
                    .unwrap()
                    .file_type()
                    .is_symlink()
            );
            assert_eq!(
                skill_library::skill_bundle_fingerprint(&target).unwrap(),
                skill_library::skill_bundle_fingerprint(&bundled.join(&skill.name)).unwrap()
            );
        }
        fs::write(fixture.join("loopy/SKILL.md"), "User content").unwrap();
        assert!(prepare_runtime_copies(&bundled, &fixture, true).is_err());
        assert_eq!(
            fs::read_to_string(fixture.join("loopy/SKILL.md")).unwrap(),
            "User content"
        );
        fs::remove_dir_all(fixture).unwrap();
    }

    #[test]
    fn core_runtime_copies_need_no_symlinks_and_preserve_custom_content() {
        let fixture = std::env::temp_dir().join(format!("cnerd-core-copy-{}", Uuid::new_v4()));
        let bundled = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/skills");
        prepare_runtime_copies(&bundled, &fixture, false).unwrap();
        prepare_runtime_copies(&bundled, &fixture, false).unwrap();
        assert!(!fixture.join("loopy").exists());
        assert!(!fixture.join("design-taste-frontend").exists());
        for skill in runtime_definitions(false).unwrap() {
            let target = fixture.join(&skill.name);
            assert!(
                !fs::symlink_metadata(&target)
                    .unwrap()
                    .file_type()
                    .is_symlink()
            );
            assert_eq!(
                skill_library::skill_bundle_fingerprint(&target).unwrap(),
                skill_library::skill_bundle_fingerprint(&bundled.join(&skill.name)).unwrap()
            );
        }
        fs::write(fixture.join("understand-first/SKILL.md"), "User content").unwrap();
        assert!(prepare_runtime_copies(&bundled, &fixture, false).is_err());
        assert_eq!(
            fs::read_to_string(fixture.join("understand-first/SKILL.md")).unwrap(),
            "User content"
        );
        fs::remove_dir_all(fixture).unwrap();
    }

    #[test]
    fn optional_upstream_addons_are_excluded_from_all_automatic_runtime_scopes() {
        for legacy in [false, true] {
            let definitions = runtime_definitions(legacy).unwrap();
            assert!(
                definitions
                    .iter()
                    .any(|skill| skill.name == "common-sense-ui")
            );
            assert!(!definitions.iter().any(|skill| skill.opt_in_only));
            assert!(!definitions.iter().any(|skill| {
                ["design-taste-frontend", "reverse-engineer-anything"]
                    .contains(&skill.name.as_str())
            }));
            assert_eq!(
                definitions.iter().any(|skill| skill.name == "loopy"),
                legacy
            );
        }
    }

    #[test]
    fn optional_upstream_addons_copy_complete_bundles_and_protect_project_edits() {
        let fixture = std::env::temp_dir().join(format!("cnerd-addons-{}", Uuid::new_v4()));
        let project = fixture.join("project");
        let backups = fixture.join("backups");
        fs::create_dir_all(&project).unwrap();
        let workspace = project.to_str().unwrap();
        for name in ["design-taste-frontend", "reverse-engineer-anything"] {
            let definition = portable_definition(name).unwrap();
            assert!(!definition.core);
            let source = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("resources/skills")
                .join(name);
            let expected = skill_library::skill_bundle_fingerprint(&source).unwrap();
            assert!(
                skill_library::install_portable_skill(
                    &source,
                    workspace,
                    name,
                    "stale-review",
                    false,
                    &backups
                )
                .is_err()
            );
            let target = project.join(".agents/skills").join(name);
            assert!(!target.exists());
            skill_library::install_portable_skill(
                &source,
                workspace,
                name,
                &expected.0,
                false,
                &backups,
            )
            .unwrap();
            assert_eq!(
                skill_library::skill_bundle_fingerprint(&target).unwrap(),
                expected
            );
            let again = skill_library::install_portable_skill(
                &source,
                workspace,
                name,
                &expected.0,
                false,
                &backups,
            )
            .unwrap();
            assert_eq!(again.action, "exact");
            fs::write(target.join("SKILL.md"), "Project-owned custom definition").unwrap();
            let modified = skill_library::skill_bundle_fingerprint(&target).unwrap();
            assert!(
                skill_library::install_portable_skill(
                    &source,
                    workspace,
                    name,
                    &expected.0,
                    false,
                    &backups
                )
                .is_err()
            );
            assert_eq!(
                skill_library::skill_bundle_fingerprint(&target).unwrap(),
                modified
            );
        }
        fs::remove_dir_all(fixture).unwrap();
    }

    #[test]
    fn integrity_catalog_has_one_canonical_entry_and_resolves_old_id() {
        let catalog = manifest().unwrap();
        assert_eq!(
            catalog
                .skills
                .iter()
                .filter(|skill| skill.name.contains("integrity"))
                .count(),
            1
        );
        let id = canonical_skill_id("cnerd:skill:operation-integrity");
        assert!(
            catalog
                .skills
                .iter()
                .any(|skill| skill.id == id && skill.name == "operational-integrity")
        );
        assert_eq!(
            canonical_skill_id("managed:operation-integrity"),
            "managed:operation-integrity"
        );
    }

    #[test]
    fn portable_source_lock_is_sorted_and_stable() {
        let root = std::env::temp_dir().join(format!("cnerd-source-lock-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture project");
        let workspace = root.to_string_lossy().to_string();
        record_portable_source(&workspace, github_record(".agents/skills/zeta", "zeta"))
            .expect("record zeta");
        record_portable_source(&workspace, github_record(".agents/skills/alpha", "alpha"))
            .expect("record alpha");
        let lock_path = root.join(".cnerd/sources.lock.json");
        let first = fs::read_to_string(&lock_path).expect("read lock");
        record_portable_source(&workspace, github_record(".agents/skills/alpha", "alpha"))
            .expect("record exact source again");
        let second = fs::read_to_string(&lock_path).expect("read stable lock");
        assert_eq!(first, second);
        assert!(first.find("alpha").unwrap() < first.find("zeta").unwrap());
        assert!(!first.contains("reviewed"));
        assert!(!first.contains("updatedAt"));

        fs::remove_dir_all(root).expect("remove fixture project");
    }

    #[test]
    fn portable_source_lock_removal_is_idempotent() {
        let root = std::env::temp_dir().join(format!("cnerd-source-lock-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture project");
        let workspace = root.to_string_lossy().to_string();
        record_portable_source(
            &workspace,
            PortableSourceRecord {
                definition_kind: "skill",
                provider: "shared",
                destination: ".agents/skills/loopy",
                source_type: "cnerd-bundled",
                source_url: "https://github.com/Forward-Future/loopy",
                source_path: "loopy",
                version: "1.0.0",
                fingerprint: "loopy-fingerprint",
                license: "MIT",
                resolved_commit: None,
            },
        )
        .expect("record loopy source");

        remove_portable_skill_source(&workspace, "loopy").expect("remove source");
        remove_portable_skill_source(&workspace, "loopy").expect("remove source again");
        let lock: SourceLock = serde_json::from_str(
            &fs::read_to_string(root.join(".cnerd/sources.lock.json")).expect("read lock"),
        )
        .expect("parse lock");
        assert!(lock.entries.is_empty());

        fs::remove_dir_all(root).expect("remove fixture project");
    }

    #[test]
    fn core_skills_can_be_selected_for_portable_project_copies() {
        assert!(
            portable_definition("understand-first")
                .expect("allow core copy")
                .core
        );
        assert!(
            portable_definition("common-sense-ui")
                .expect("allow core copy")
                .core
        );
        assert!(portable_definition("loopy").is_ok());
    }

    #[test]
    fn source_lock_distinguishes_library_updates_from_project_edits() {
        assert_eq!(copy_state("new", "new", Some("old")), "exact");
        assert_eq!(copy_state("new", "old", Some("old")), "update-available");
        assert_eq!(copy_state("new", "project-edit", Some("old")), "modified");
        assert_eq!(copy_state("new", "unknown", None), "modified");
    }
}
