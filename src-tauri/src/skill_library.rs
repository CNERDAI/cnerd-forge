use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
};

use chrono::Utc;
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::core::{
    AvailableSkillSnapshot, LibraryBundleFile, LibraryDefinitionMutationResult,
    LibraryImportResult, LibraryInventory, LibraryItem, LibraryProjectUsage, LibraryScanRootResult,
    LibrarySourceLocation, ProjectSkillMutationResult, SkillCreationResult,
};

pub const MAX_SCAN_ROOTS: usize = 9;
const MAX_SCAN_DEPTH: usize = 18;
const MAX_SCANNED_DIRECTORIES: usize = 20_000;
const MAX_LIBRARY_ITEMS: usize = 1_000;
const MAX_WARNINGS: usize = 100;
const MAX_PREVIEW_BYTES: u64 = 16 * 1024;
const MAX_DEFINITION_BYTES: u64 = 512 * 1024;
const MAX_BUNDLE_FILES: usize = 500;
const MAX_BUNDLE_BYTES: u64 = 16 * 1024 * 1024;
const MAX_BUNDLE_DEPTH: usize = 16;
const MANAGED_LIBRARY_DIRECTORY: &str = "global-library";

#[derive(Debug, Clone)]
struct Candidate {
    kind: String,
    provider: String,
    logical_name: String,
    name: String,
    description: String,
    fingerprint: String,
    source_path: PathBuf,
    destination_path: PathBuf,
    content_preview: String,
    preview_truncated: bool,
    valid: bool,
    file_count: usize,
    size_bytes: u64,
    bundle_files: Vec<LibraryBundleFile>,
}

#[derive(Debug, Clone)]
struct BundleManifest {
    fingerprint: String,
    file_count: usize,
    size_bytes: u64,
    files: Vec<LibraryBundleFile>,
}

struct ProjectSkillTarget {
    skill_root: PathBuf,
    definition_path: PathBuf,
    relative_root: PathBuf,
    namespace: String,
    logical_name: String,
}

pub fn scan(
    project_id: &str,
    workspace_path: &str,
    requested_roots: &[String],
) -> Result<LibraryInventory, String> {
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    scan_library(project_id, Some(&project_root), requested_roots)
}

pub(crate) fn scan_managed_library(managed_root: &Path) -> Result<LibraryInventory, String> {
    scan_library("", None, &[managed_root.to_string_lossy().to_string()])
}

fn scan_library(
    project_id: &str,
    project_root: Option<&Path>,
    requested_roots: &[String],
) -> Result<LibraryInventory, String> {
    if requested_roots.is_empty() {
        return Err("Choose at least one folder to scan.".to_string());
    }
    if requested_roots.len() > MAX_SCAN_ROOTS {
        return Err(format!(
            "Choose no more than {MAX_SCAN_ROOTS} scan folders."
        ));
    }

    let mut roots = BTreeSet::new();
    let mut warnings = Vec::new();
    for requested in requested_roots {
        match fs::canonicalize(requested) {
            Ok(root) if root.is_dir() => {
                roots.insert(root);
            }
            Ok(_) => push_warning(
                &mut warnings,
                format!("Skipped {requested}: choose a folder, not a file."),
            ),
            Err(error) => push_warning(
                &mut warnings,
                format!("Skipped {requested}: the folder could not be opened ({error})."),
            ),
        }
    }
    if roots.is_empty() {
        return Err("None of the selected scan folders could be opened.".to_string());
    }

    let mut candidates = Vec::new();
    let mut truncated = false;
    let mut scan_root_results = Vec::new();
    for root in &roots {
        // Each configured root gets its own traversal budget. A broad folder
        // must not starve a later, more useful skills directory.
        let mut scanned_directories = 0_usize;
        let root_candidates = candidates.len();
        let mut root_truncated = false;
        let warning_start = warnings.len();
        scan_root(
            root,
            &mut candidates,
            &mut warnings,
            &mut root_truncated,
            &mut scanned_directories,
            root_candidates,
        );
        if root_truncated {
            truncated = true;
            push_warning(
                &mut warnings,
                format!(
                    "Scan truncated for {} after {} directories and {} candidates.",
                    root.display(),
                    scanned_directories,
                    candidates.len().saturating_sub(root_candidates)
                ),
            );
        }
        scan_root_results.push(LibraryScanRootResult {
            root: root.to_string_lossy().to_string(),
            status: if root_truncated {
                "truncated"
            } else if warnings.len() > warning_start {
                "incomplete"
            } else {
                "complete"
            }
            .to_string(),
            scanned_directories,
            candidate_count: candidates.len().saturating_sub(root_candidates),
            truncated: root_truncated,
            warnings: warnings[warning_start..].to_vec(),
        });
    }

    let mut grouped: BTreeMap<String, (Candidate, Vec<PathBuf>)> = BTreeMap::new();
    for candidate in candidates {
        let key = format!(
            "{}\u{0}{}\u{0}{}\u{0}{}",
            candidate.kind,
            candidate.provider,
            candidate.logical_name.to_lowercase(),
            candidate.fingerprint
        );
        grouped
            .entry(key)
            .and_modify(|(_, paths)| {
                if !paths.contains(&candidate.source_path) {
                    paths.push(candidate.source_path.clone());
                }
            })
            .or_insert_with(|| {
                let source_path = candidate.source_path.clone();
                (candidate, vec![source_path])
            });
    }

    let exact_copy_count = grouped
        .values()
        .map(|(_, paths)| paths.len().saturating_sub(1))
        .sum();
    let mut variant_counts: BTreeMap<String, usize> = BTreeMap::new();
    for (candidate, _) in grouped.values() {
        *variant_counts.entry(identity_key(candidate)).or_default() += 1;
    }
    let variant_group_count = variant_counts.values().filter(|count| **count > 1).count();

    let mut items = Vec::new();
    for (_, (candidate, mut source_paths)) in grouped {
        source_paths.sort();
        source_paths.dedup();
        let project_state = project_root.map_or_else(
            || "missing".to_string(),
            |root| {
                let destination = root.join(&candidate.destination_path);
                match fs::symlink_metadata(&destination) {
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        "missing".to_string()
                    }
                    Err(error) => {
                        push_warning(
                            &mut warnings,
                            format!(
                                "Could not inspect {} in the project: {error}",
                                candidate.destination_path.to_string_lossy()
                            ),
                        );
                        "modified".to_string()
                    }
                    Ok(metadata) if metadata.file_type().is_symlink() => {
                        match fs::canonicalize(&destination).and_then(|resolved| {
                            manifest_for_item(&candidate.kind, &resolved)
                                .map(|manifest| (resolved, manifest))
                                .map_err(std::io::Error::other)
                        }) {
                            Ok((resolved, manifest))
                                if candidate.kind == "skill"
                                    && source_paths.contains(&resolved)
                                    && manifest.fingerprint == candidate.fingerprint =>
                            {
                                "linked".to_string()
                            }
                            Ok(_) => "modified".to_string(),
                            Err(error) => {
                                push_warning(
                                    &mut warnings,
                                    format!(
                                        "Could not verify linked project item {}: {error}",
                                        candidate.destination_path.to_string_lossy()
                                    ),
                                );
                                "modified".to_string()
                            }
                        }
                    }
                    Ok(_) => match manifest_for_item(&candidate.kind, &destination) {
                        Ok(manifest) if manifest.fingerprint == candidate.fingerprint => {
                            "exact".to_string()
                        }
                        Ok(_) => "modified".to_string(),
                        Err(error) => {
                            push_warning(
                                &mut warnings,
                                format!(
                                    "Could not compare {} with the project: {error}",
                                    candidate.destination_path.to_string_lossy()
                                ),
                            );
                            "modified".to_string()
                        }
                    },
                }
            },
        );
        let variant_count = *variant_counts.get(&identity_key(&candidate)).unwrap_or(&1);
        let source_locations = source_paths
            .into_iter()
            .map(|path| LibrarySourceLocation {
                scope: if project_root.is_some_and(|root| path.starts_with(root)) {
                    "project".to_string()
                } else {
                    "global".to_string()
                },
                path: path.to_string_lossy().to_string(),
            })
            .collect::<Vec<_>>();
        let scope = if source_locations
            .iter()
            .any(|source| source.scope == "global")
        {
            "global"
        } else {
            "project"
        };
        items.push(LibraryItem {
            id: format!(
                "{}:{}:{}:{}",
                candidate.kind,
                candidate.provider,
                candidate.logical_name,
                &candidate.fingerprint[..12]
            ),
            kind: candidate.kind,
            provider: candidate.provider,
            name: candidate.name,
            description: candidate.description,
            fingerprint: candidate.fingerprint,
            source_path: candidate.source_path.to_string_lossy().to_string(),
            source_locations,
            scope: scope.to_string(),
            destination_path: candidate
                .destination_path
                .to_string_lossy()
                .replace('\\', "/"),
            project_state,
            content_preview: candidate.content_preview,
            preview_truncated: candidate.preview_truncated,
            valid: candidate.valid,
            file_count: candidate.file_count,
            size_bytes: candidate.size_bytes,
            variant_count,
            bundle_files: candidate.bundle_files,
            project_usages: Vec::new(),
        });
    }
    items.sort_by(|left, right| {
        left.kind
            .cmp(&right.kind)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then_with(|| left.provider.cmp(&right.provider))
            .then_with(|| left.fingerprint.cmp(&right.fingerprint))
    });

    Ok(LibraryInventory {
        project_id: project_id.to_string(),
        scan_roots: roots
            .into_iter()
            .map(|path| path.to_string_lossy().to_string())
            .collect(),
        managed_root: None,
        scanned_at: Utc::now().to_rfc3339(),
        items,
        exact_copy_count,
        variant_group_count,
        warnings,
        truncated,
        scan_root_results,
    })
}

pub fn attach_project_usages(
    inventory: &mut LibraryInventory,
    projects: &[(String, String, String)],
) {
    for item in &mut inventory.items {
        let destination = Path::new(&item.destination_path);
        let components = destination.components().collect::<Vec<_>>();
        if item.kind != "skill"
            || destination.is_absolute()
            || components.len() != 3
            || !components
                .iter()
                .all(|component| matches!(component, Component::Normal(_)))
            || components[1].as_os_str() != "skills"
        {
            continue;
        }

        let reviewed_sources = item
            .source_locations
            .iter()
            .filter_map(|source| fs::canonicalize(&source.path).ok())
            .collect::<BTreeSet<_>>();
        let mut usages = Vec::new();
        for (project_id, project_name, workspace_path) in projects {
            let Ok(project_root) = fs::canonicalize(workspace_path) else {
                continue;
            };
            if !project_root.is_dir() {
                continue;
            }
            let skill_path = project_root.join(destination);
            let Ok(metadata) = fs::symlink_metadata(&skill_path) else {
                continue;
            };
            let relationship = if metadata.file_type().is_symlink() {
                let Ok(resolved) = fs::canonicalize(&skill_path) else {
                    continue;
                };
                if !reviewed_sources.contains(&resolved) {
                    continue;
                }
                "linked"
            } else if metadata.is_dir()
                && manifest_for_directory(&skill_path)
                    .is_ok_and(|manifest| manifest.fingerprint == item.fingerprint)
            {
                "copy"
            } else {
                continue;
            };
            usages.push(LibraryProjectUsage {
                project_id: project_id.clone(),
                project_name: project_name.clone(),
                workspace_path: workspace_path.clone(),
                skill_path: skill_path.to_string_lossy().to_string(),
                relationship: relationship.to_string(),
            });
        }
        usages.sort_by(|left, right| {
            (left.relationship != "linked")
                .cmp(&(right.relationship != "linked"))
                .then_with(|| {
                    left.project_name
                        .to_lowercase()
                        .cmp(&right.project_name.to_lowercase())
                })
                .then_with(|| left.workspace_path.cmp(&right.workspace_path))
        });
        item.project_usages = usages;
    }
}

pub fn managed_global_root(app_data_root: &Path) -> Result<PathBuf, String> {
    let root = app_data_root.join(MANAGED_LIBRARY_DIRECTORY);
    fs::create_dir_all(&root)
        .map_err(|error| format!("Could not create the CNERD Global Library: {error}"))?;
    fs::canonicalize(&root)
        .map_err(|error| format!("Could not resolve the CNERD Global Library: {error}"))
}

pub(crate) fn existing_managed_global_root(
    app_data_root: &Path,
) -> Result<Option<PathBuf>, String> {
    match fs::canonicalize(app_data_root.join(MANAGED_LIBRARY_DIRECTORY)) {
        Ok(root) => Ok(Some(root)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!(
            "Could not resolve the CNERD Global Library: {error}"
        )),
    }
}

pub fn standard_local_skill_roots(home_root: &Path) -> Vec<String> {
    [
        home_root.join(".codex").join("skills"),
        home_root.join(".agents").join("skills"),
        home_root.join(".claude").join("skills"),
    ]
    .into_iter()
    .filter_map(|path| fs::canonicalize(path).ok())
    .filter(|path| path.is_dir())
    .collect::<BTreeSet<_>>()
    .into_iter()
    .map(|path| path.to_string_lossy().to_string())
    .collect()
}

pub fn complete_skill_scan_roots(
    requested_roots: Vec<String>,
    home_root: &Path,
    managed_root: &Path,
) -> Vec<String> {
    let same_root = |left: &str, right: &Path| {
        fs::canonicalize(left)
            .ok()
            .zip(fs::canonicalize(right).ok())
            .is_some_and(|(left, right)| left == right)
    };
    let same_requested_root = |left: &str, right: &str| {
        left == right
            || fs::canonicalize(left)
                .ok()
                .zip(fs::canonicalize(right).ok())
                .is_some_and(|(left, right)| left == right)
    };
    let mut roots: Vec<String> = Vec::new();
    for root in requested_roots {
        if same_root(&root, managed_root)
            || roots
                .iter()
                .any(|existing| same_requested_root(existing, &root))
            || roots.len() >= MAX_SCAN_ROOTS - 1
        {
            continue;
        }
        roots.push(root);
    }
    for root in standard_local_skill_roots(home_root) {
        if roots
            .iter()
            .any(|existing| same_requested_root(existing, &root))
            || roots.len() >= MAX_SCAN_ROOTS - 1
        {
            continue;
        }
        roots.push(root);
    }
    roots.push(managed_root.to_string_lossy().to_string());
    roots
}

pub fn available_project_skill_snapshots(
    workspace_path: &str,
) -> Result<Vec<AvailableSkillSnapshot>, String> {
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let skills_root = project_root.join(".agents").join("skills");
    let entries = match fs::read_dir(&skills_root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(format!("Project skills could not be discovered: {error}")),
    };
    let mut snapshots = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.join("SKILL.md").is_file() {
            continue;
        }
        let Some(name) = path
            .file_name()
            .and_then(|value| value.to_str())
            .map(str::to_string)
        else {
            continue;
        };
        let (fingerprint, _, _) = skill_bundle_fingerprint(&path)?;
        snapshots.push(AvailableSkillSnapshot {
            name,
            description: String::new(),
            version: "project".to_string(),
            fingerprint,
            source: "Project Agent Team".to_string(),
        });
    }
    snapshots.sort_by(|left, right| left.name.cmp(&right.name));
    Ok(snapshots)
}

pub fn validate_new_skill_proposal(logical_name: &str, contents: &str) -> Result<(), String> {
    validate_skill_identifier(logical_name)?;
    validate_skill_contents(contents)?;
    let configured_name = frontmatter_value(contents, "name").ok_or_else(|| {
        "Add the skill name to the SKILL.md frontmatter before saving.".to_string()
    })?;
    if configured_name != logical_name {
        return Err(
            "The skill folder name must match the name in the SKILL.md frontmatter.".to_string(),
        );
    }
    Ok(())
}

pub fn create_managed_skill(
    app_data_root: &Path,
    workspace_path: &str,
    logical_name: &str,
    contents: &str,
    copy_to_project: bool,
) -> Result<SkillCreationResult, String> {
    validate_new_skill_proposal(logical_name, contents)?;
    let managed_root = managed_global_root(app_data_root)?;
    let skill_parent = managed_root.join(".agents").join("skills");
    fs::create_dir_all(&skill_parent)
        .map_err(|error| format!("Could not create the CNERD skill folder: {error}"))?;
    let canonical_parent = fs::canonicalize(&skill_parent)
        .map_err(|error| format!("Could not resolve the CNERD skill folder: {error}"))?;
    if !canonical_parent.starts_with(&managed_root) {
        return Err("The CNERD skill folder resolves outside the managed library.".to_string());
    }

    let target = canonical_parent.join(logical_name);
    match fs::symlink_metadata(&target) {
        Ok(_) => {
            return Err(
                "A skill with this name already exists in the CNERD Global Library.".to_string(),
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(format!("Could not inspect the skill destination: {error}")),
    }

    let temporary = canonical_parent.join(format!(".cnerd-new-skill-{}", Uuid::new_v4()));
    fs::create_dir(&temporary)
        .map_err(|error| format!("Could not prepare the new skill: {error}"))?;
    if let Err(error) = fs::write(temporary.join("SKILL.md"), contents.as_bytes()) {
        let _ = remove_path(&temporary);
        return Err(format!("Could not prepare the new SKILL.md: {error}"));
    }
    if let Err(error) = fs::rename(&temporary, &target) {
        let _ = remove_path(&temporary);
        return Err(format!(
            "Could not add the new skill to the CNERD Library: {error}"
        ));
    }

    let manifest = match manifest_for_directory(&target) {
        Ok(manifest) => manifest,
        Err(error) => {
            let _ = remove_path(&target);
            return Err(format!("The new skill could not be verified: {error}"));
        }
    };
    let project_path = if copy_to_project {
        match install_portable_skill(
            &target,
            workspace_path,
            logical_name,
            &manifest.fingerprint,
            false,
            app_data_root,
        ) {
            Ok(result) => Some(
                PathBuf::from(result.project_path)
                    .join("SKILL.md")
                    .to_string_lossy()
                    .to_string(),
            ),
            Err(error) => {
                let rollback_error = remove_path(&target).err();
                return Err(match rollback_error {
                    Some(rollback_error) => format!(
                        "The project copy failed ({error}), and the new global skill could not be rolled back: {rollback_error}"
                    ),
                    None => format!(
                        "The project copy failed, so the new global skill was rolled back: {error}"
                    ),
                });
            }
        }
    } else {
        None
    };

    Ok(SkillCreationResult {
        library_path: target.join("SKILL.md").to_string_lossy().to_string(),
        project_path,
        fingerprint: manifest.fingerprint,
        catalog_id: format!("managed:{logical_name}"),
    })
}

pub fn skill_bundle_fingerprint(path: &Path) -> Result<(String, usize, u64), String> {
    let manifest = manifest_for_directory(path)?;
    Ok((
        manifest.fingerprint,
        manifest.file_count,
        manifest.size_bytes,
    ))
}

pub(crate) fn skill_bundle_files(path: &Path) -> Result<Vec<String>, String> {
    Ok(manifest_for_directory(path)?
        .files
        .into_iter()
        .map(|file| file.path)
        .collect())
}

pub fn skill_bundle_fingerprint_from_files(files: &[(String, Vec<u8>)]) -> String {
    let mut sorted = files.to_vec();
    sorted.sort_by(|left, right| left.0.cmp(&right.0));
    fingerprint_ordered_bundle(&sorted)
}

pub(crate) fn fingerprint_directory_bundle(files: &mut [(String, Vec<u8>)]) -> String {
    files.sort_by(|left, right| Path::new(&left.0).cmp(Path::new(&right.0)));
    fingerprint_ordered_bundle(files)
}

fn fingerprint_ordered_bundle(files: &[(String, Vec<u8>)]) -> String {
    let mut hasher = Sha256::new();
    for (relative, bytes) in files {
        update_hash(&mut hasher, relative, bytes);
    }
    hex_digest(&hasher.finalize())
}

pub fn install_portable_skill(
    source_root: &Path,
    workspace_path: &str,
    logical_name: &str,
    expected_fingerprint: &str,
    replace: bool,
    backup_root: &Path,
) -> Result<ProjectSkillMutationResult, String> {
    if logical_name.is_empty()
        || logical_name.len() > 64
        || !logical_name.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || matches!(character, '-' | '_')
        })
    {
        return Err(
            "Skill identifiers must use lowercase letters, numbers, hyphens, or underscores."
                .to_string(),
        );
    }
    let source = fs::canonicalize(source_root)
        .map_err(|error| format!("The bundled skill could not be resolved: {error}"))?;
    if !source.join("SKILL.md").is_file() {
        return Err("The bundled skill is missing SKILL.md.".to_string());
    }
    let source_manifest = manifest_for_directory(&source)?;
    if source_manifest.fingerprint != expected_fingerprint {
        return Err(
            "The bundled skill changed after it was reviewed. Reload and try again.".to_string(),
        );
    }
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let relative_root = PathBuf::from(".agents").join("skills").join(logical_name);
    let target = project_root.join(&relative_root);
    let mut backup_path = None;
    if fs::symlink_metadata(&target).is_ok() {
        let metadata = fs::symlink_metadata(&target).map_err(|error| {
            format!("The existing project skill could not be inspected: {error}")
        })?;
        if metadata.file_type().is_symlink() {
            return Err(
                "Replace the symbolic link manually before installing a portable copy.".to_string(),
            );
        }
        let current = manifest_for_directory(&target)?;
        if current.fingerprint == source_manifest.fingerprint {
            return Ok(ProjectSkillMutationResult {
                action: "exact".to_string(),
                project_path: target.to_string_lossy().to_string(),
                global_path: None,
                backup_path: None,
                fingerprint: current.fingerprint,
            });
        }
        if !replace {
            return Err(
                "The project has a modified copy. Review and confirm replacement first."
                    .to_string(),
            );
        }
        let backup_set = backup_root.join("bundled-skill-imports").join(format!(
            "{}-{}",
            Utc::now().format("%Y%m%dT%H%M%S%.3fZ"),
            Uuid::new_v4()
        ));
        let backup_target = backup_set.join(&relative_root);
        copy_directory(&target, &backup_target)?;
        let backup = manifest_for_directory(&backup_target)?;
        if backup.fingerprint != current.fingerprint {
            let _ = remove_path(&backup_set);
            return Err(
                "The project skill was not changed because its backup did not verify.".to_string(),
            );
        }
        backup_path = Some(backup_target.to_string_lossy().to_string());
    }
    let parent = target
        .parent()
        .ok_or_else(|| "The portable skill destination is invalid.".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("The project skill folder could not be created: {error}"))?;
    let temporary = parent.join(format!(".cnerd-skill-{}", Uuid::new_v4()));
    copy_directory(&source, &temporary)?;
    if target.exists() {
        remove_path(&target).map_err(|error| {
            format!("The existing project skill could not be replaced: {error}")
        })?;
    }
    fs::rename(&temporary, &target)
        .map_err(|error| format!("The portable skill could not be installed: {error}"))?;
    let installed = manifest_for_directory(&target)?;
    if installed.fingerprint != source_manifest.fingerprint {
        return Err("The portable skill copy did not match the reviewed bundle.".to_string());
    }
    Ok(ProjectSkillMutationResult {
        action: if backup_path.is_some() {
            "replaced"
        } else {
            "created"
        }
        .to_string(),
        project_path: target.to_string_lossy().to_string(),
        global_path: None,
        backup_path,
        fingerprint: installed.fingerprint,
    })
}

pub fn link_managed_skill(
    app_data_root: &Path,
    workspace_path: &str,
    source_path: &str,
    expected_fingerprint: &str,
) -> Result<ProjectSkillMutationResult, String> {
    let managed_root = managed_global_root(app_data_root)?;
    let source = fs::canonicalize(source_path)
        .map_err(|error| format!("The library skill could not be resolved: {error}"))?;
    if !source.starts_with(&managed_root) || !source.is_dir() {
        return Err("Only skills in the CNERD Global Library can be linked.".to_string());
    }
    let definition = source.join("SKILL.md");
    let candidate = build_candidate(&definition)?
        .filter(|candidate| candidate.kind == "skill" && candidate.source_path == source)
        .ok_or_else(|| "The selected library item is not a valid skill bundle.".to_string())?;
    if !candidate.valid {
        return Err("Fix the skill metadata before linking it to a project.".to_string());
    }
    if candidate.fingerprint != expected_fingerprint {
        return Err("The library skill changed after review. Rescan and try again.".to_string());
    }

    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let target = project_root.join(&candidate.destination_path);
    if !target.starts_with(&project_root) {
        return Err("The derived project skill destination is unsafe.".to_string());
    }
    match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            let resolved = fs::canonicalize(&target)
                .map_err(|error| format!("The current project link is broken: {error}"))?;
            if resolved != source {
                return Err(
                    "A different symbolic link already occupies this project skill path."
                        .to_string(),
                );
            }
        }
        Ok(_) => {
            return Err(
                "A project copy already occupies this destination. Move or remove it before linking."
                    .to_string(),
            );
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = target
                .parent()
                .ok_or_else(|| "The project skill destination has no parent.".to_string())?;
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create the project skill folder: {error}"))?;
            create_directory_link(&source, &target)?;
        }
        Err(error) => return Err(format!("Could not inspect the project skill path: {error}")),
    }
    if fs::canonicalize(&target).ok().as_deref() != Some(source.as_path()) {
        let _ = remove_directory_link(&target);
        return Err("The project skill link could not be verified.".to_string());
    }
    Ok(ProjectSkillMutationResult {
        action: "linked".to_string(),
        project_path: target.join("SKILL.md").to_string_lossy().to_string(),
        global_path: Some(source.to_string_lossy().to_string()),
        backup_path: None,
        fingerprint: candidate.fingerprint,
    })
}

pub fn unlink_managed_skill(
    app_data_root: &Path,
    workspace_path: &str,
    relative_path: &str,
) -> Result<ProjectSkillMutationResult, String> {
    let relative = Path::new(relative_path);
    let components = relative.components().collect::<Vec<_>>();
    if relative.is_absolute()
        || components
            .iter()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
        || components.len() != 4
        || components[1].as_os_str() != "skills"
        || components[3].as_os_str() != "SKILL.md"
    {
        return Err("Only a linked project skill can be unlinked here.".to_string());
    }
    if components[0]
        .as_os_str()
        .to_str()
        .and_then(provider_for_namespace)
        .is_none()
    {
        return Err("The linked skill provider is not supported.".to_string());
    }
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let link_root = project_root
        .join(components[0].as_os_str())
        .join("skills")
        .join(components[2].as_os_str());
    let parent = link_root
        .parent()
        .ok_or("The linked skill has no parent folder")?
        .canonicalize()
        .map_err(|error| format!("The linked skill parent could not be resolved: {error}"))?;
    if !parent.starts_with(&project_root) {
        return Err("The linked skill parent resolves outside the open project.".to_string());
    }
    let metadata = fs::symlink_metadata(&link_root)
        .map_err(|error| format!("The linked skill could not be inspected: {error}"))?;
    if !metadata.file_type().is_symlink() {
        return Err("This project skill is a regular copy, not a library link.".to_string());
    }
    let source = fs::canonicalize(&link_root)
        .map_err(|error| format!("The linked skill source could not be resolved: {error}"))?;
    let managed_root = managed_global_root(app_data_root)?;
    if source == managed_root || !source.starts_with(&managed_root) {
        return Err("Only links to the CNERD Global Library can be removed here.".to_string());
    }
    let manifest = manifest_for_directory(&source)?;
    remove_directory_link(&link_root)
        .map_err(|error| format!("Could not unlink the project skill: {error}"))?;
    Ok(ProjectSkillMutationResult {
        action: "unlinked".to_string(),
        project_path: link_root.join("SKILL.md").to_string_lossy().to_string(),
        global_path: Some(source.to_string_lossy().to_string()),
        backup_path: None,
        fingerprint: manifest.fingerprint,
    })
}

pub fn rollback_import(kind: &str, result: &LibraryImportResult) -> Result<(), String> {
    let target = PathBuf::from(&result.target_path);
    if let Some(backup_path) = result.backup_path.as_deref() {
        let backup = PathBuf::from(backup_path);
        let backup_manifest = manifest_for_item(kind, &backup)?;
        if target.exists() {
            remove_path(&target).map_err(|error| {
                format!("Rollback could not remove the imported definition: {error}")
            })?;
        }
        copy_item(kind, &backup, &target)?;
        let restored = manifest_for_item(kind, &target)?;
        if restored.fingerprint != backup_manifest.fingerprint {
            return Err("Rollback did not restore the verified backup exactly.".to_string());
        }
    } else if target.exists() {
        remove_path(&target)
            .map_err(|error| format!("Rollback could not remove the new definition: {error}"))?;
    }
    Ok(())
}

pub fn save_project_skill(
    workspace_path: &str,
    relative_path: &str,
    contents: &str,
    backup_root: &Path,
) -> Result<ProjectSkillMutationResult, String> {
    validate_skill_contents(contents)?;
    let target = resolve_project_skill(workspace_path, relative_path)?;
    let current_size = fs::metadata(&target.definition_path)
        .map_err(|error| format!("The project skill could not be inspected: {error}"))?
        .len();
    if current_size > MAX_PREVIEW_BYTES {
        return Err(
            "This SKILL.md is larger than the safe in-app editor limit. Use a full file editor."
                .to_string(),
        );
    }
    let backup_path = backup_project_skill(&target, backup_root, "edit")?;
    let temporary = target
        .skill_root
        .join(format!(".cnerd-edit-{}", Uuid::new_v4()));
    fs::write(&temporary, contents.as_bytes())
        .map_err(|error| format!("Could not write the edited skill: {error}"))?;
    let rollback = target
        .skill_root
        .join(format!(".cnerd-original-{}", Uuid::new_v4()));
    fs::rename(&target.definition_path, &rollback)
        .map_err(|error| format!("Could not prepare the existing skill for editing: {error}"))?;
    if let Err(error) = fs::rename(&temporary, &target.definition_path) {
        let _ = fs::rename(&rollback, &target.definition_path);
        let _ = remove_path(&temporary);
        return Err(format!("Could not install the edited skill: {error}"));
    }
    if let Err(error) = remove_path(&rollback) {
        return Err(format!(
            "The skill was saved, but its temporary original could not be removed: {error}"
        ));
    }
    let manifest = manifest_for_directory(&target.skill_root)?;
    Ok(ProjectSkillMutationResult {
        action: "saved".to_string(),
        project_path: target.definition_path.to_string_lossy().to_string(),
        global_path: None,
        backup_path: Some(backup_path.to_string_lossy().to_string()),
        fingerprint: manifest.fingerprint,
    })
}

pub fn delete_project_skill(
    workspace_path: &str,
    relative_path: &str,
    backup_root: &Path,
) -> Result<ProjectSkillMutationResult, String> {
    let target = resolve_project_skill(workspace_path, relative_path)?;
    let manifest = manifest_for_directory(&target.skill_root)?;
    let backup_path = backup_project_skill(&target, backup_root, "delete")?;
    remove_path(&target.skill_root)
        .map_err(|error| format!("Could not remove the project skill: {error}"))?;
    Ok(ProjectSkillMutationResult {
        action: "deleted".to_string(),
        project_path: target.definition_path.to_string_lossy().to_string(),
        global_path: None,
        backup_path: Some(backup_path.to_string_lossy().to_string()),
        fingerprint: manifest.fingerprint,
    })
}

pub fn move_project_skill_to_global(
    workspace_path: &str,
    relative_path: &str,
    app_data_root: &Path,
) -> Result<ProjectSkillMutationResult, String> {
    let target = resolve_project_skill(workspace_path, relative_path)?;
    let contents = fs::read_to_string(&target.definition_path)
        .map_err(|error| format!("Could not read the project skill: {error}"))?;
    validate_skill_contents(&contents)?;
    let source_manifest = manifest_for_directory(&target.skill_root)?;
    let global_root = managed_global_root(app_data_root)?;
    let global_target = global_root
        .join(&target.namespace)
        .join("skills")
        .join(&target.logical_name);
    if !global_target.starts_with(&global_root) {
        return Err("The derived global-library destination is unsafe.".to_string());
    }

    let mut created_global = false;
    match fs::symlink_metadata(&global_target) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(
                "A symbolic link occupies this CNERD Global Library destination.".to_string(),
            );
        }
        Ok(_) => {
            let global_manifest = manifest_for_directory(&global_target)?;
            if global_manifest.fingerprint != source_manifest.fingerprint {
                return Err(
                    "The CNERD Global Library already has a different version. Review that global skill before replacing or deleting either copy."
                        .to_string(),
                );
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = global_target
                .parent()
                .ok_or_else(|| "The global skill has no destination folder.".to_string())?;
            fs::create_dir_all(parent).map_err(|error| {
                format!("Could not create the global skill destination: {error}")
            })?;
            let temporary = parent.join(format!(".cnerd-promote-{}", Uuid::new_v4()));
            copy_directory(&target.skill_root, &temporary)?;
            let copied_manifest = manifest_for_directory(&temporary)?;
            if copied_manifest.fingerprint != source_manifest.fingerprint {
                let _ = remove_path(&temporary);
                return Err("The global copy did not match the project skill.".to_string());
            }
            if let Err(error) = fs::rename(&temporary, &global_target) {
                let _ = remove_path(&temporary);
                return Err(format!(
                    "Could not add the skill to the global library: {error}"
                ));
            }
            created_global = true;
        }
        Err(error) => {
            return Err(format!(
                "Could not inspect the global skill destination: {error}"
            ));
        }
    }

    let backup_path = match backup_project_skill(&target, app_data_root, "move") {
        Ok(path) => path,
        Err(error) => {
            if created_global {
                let _ = remove_path(&global_target);
            }
            return Err(error);
        }
    };
    if let Err(error) = remove_path(&target.skill_root) {
        if created_global {
            let _ = remove_path(&global_target);
        }
        return Err(format!(
            "The project copy could not be removed after backup: {error}"
        ));
    }
    if let Err(error) = create_directory_link(&global_target, &target.skill_root) {
        let _ = copy_directory(&backup_path, &target.skill_root);
        if created_global {
            let _ = remove_path(&global_target);
        }
        return Err(format!(
            "The global skill was not kept because the project link failed: {error}"
        ));
    }
    if fs::canonicalize(&target.skill_root).ok().as_deref()
        != fs::canonicalize(&global_target).ok().as_deref()
    {
        let _ = remove_directory_link(&target.skill_root);
        let _ = copy_directory(&backup_path, &target.skill_root);
        if created_global {
            let _ = remove_path(&global_target);
        }
        return Err("The project link did not resolve to the verified global skill.".to_string());
    }

    Ok(ProjectSkillMutationResult {
        action: "moved".to_string(),
        project_path: target.definition_path.to_string_lossy().to_string(),
        global_path: Some(global_target.to_string_lossy().to_string()),
        backup_path: Some(backup_path.to_string_lossy().to_string()),
        fingerprint: source_manifest.fingerprint,
    })
}

pub fn materialize_linked_project_skill(
    workspace_path: &str,
    relative_path: &str,
    backup_root: &Path,
) -> Result<ProjectSkillMutationResult, String> {
    let relative = Path::new(relative_path);
    let components = relative.components().collect::<Vec<_>>();
    if relative.is_absolute()
        || components.len() != 4
        || components[1].as_os_str() != "skills"
        || components[3].as_os_str() != "SKILL.md"
    {
        return Err("Only a linked project skill can be copied into the project.".to_string());
    }
    let namespace = components[0]
        .as_os_str()
        .to_str()
        .filter(|value| provider_for_namespace(value).is_some())
        .ok_or_else(|| "The linked skill provider is not supported.".to_string())?;
    let logical_name = components[2]
        .as_os_str()
        .to_str()
        .filter(|value| {
            !value.is_empty()
                && value.chars().all(|character| {
                    character.is_ascii_alphanumeric() || character == '-' || character == '_'
                })
        })
        .ok_or_else(|| "The linked skill name is missing.".to_string())?;
    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let link_root = project_root
        .join(namespace)
        .join("skills")
        .join(logical_name);
    let parent = link_root
        .parent()
        .ok_or_else(|| "The linked skill has no project parent folder.".to_string())?;
    let canonical_parent = fs::canonicalize(parent)
        .map_err(|error| format!("The linked skill parent could not be resolved: {error}"))?;
    if !canonical_parent.starts_with(&project_root) {
        return Err("The linked skill parent resolves outside the open project.".to_string());
    }
    let metadata = fs::symlink_metadata(&link_root)
        .map_err(|error| format!("The linked project skill could not be inspected: {error}"))?;
    if !metadata.file_type().is_symlink() {
        return Err("This skill is already a regular project copy.".to_string());
    }
    let source_root = fs::canonicalize(&link_root)
        .map_err(|error| format!("The linked skill source could not be resolved: {error}"))?;
    if source_root.starts_with(&project_root) {
        return Err("The linked skill already resolves inside the project.".to_string());
    }
    let source_definition = source_root.join("SKILL.md");
    let contents = fs::read_to_string(&source_definition)
        .map_err(|error| format!("Could not read the linked skill definition: {error}"))?;
    validate_skill_contents(&contents)?;
    let source_manifest = manifest_for_directory(&source_root)?;

    let backup_set = backup_root.join("project-skill-backups").join(format!(
        "materialize-{}-{}",
        Utc::now().format("%Y%m%dT%H%M%SZ"),
        Uuid::new_v4()
    ));
    let backup_record = backup_set
        .join(namespace)
        .join("skills")
        .join(format!("{logical_name}.symlink.txt"));
    fs::create_dir_all(
        backup_record
            .parent()
            .ok_or_else(|| "The linked-skill backup has no parent folder.".to_string())?,
    )
    .map_err(|error| format!("Could not create the linked-skill backup: {error}"))?;
    let source_record = source_root.to_string_lossy().to_string();
    fs::write(&backup_record, source_record.as_bytes())
        .map_err(|error| format!("Could not record the linked skill source: {error}"))?;
    if fs::read_to_string(&backup_record).ok().as_deref() != Some(source_record.as_str()) {
        let _ = remove_path(&backup_set);
        return Err(
            "The linked skill was not changed because its backup did not verify.".to_string(),
        );
    }

    let temporary = parent.join(format!(".cnerd-materialize-{}", Uuid::new_v4()));
    copy_directory(&source_root, &temporary)?;
    let copied_manifest = manifest_for_directory(&temporary)?;
    if copied_manifest.fingerprint != source_manifest.fingerprint {
        let _ = remove_path(&temporary);
        return Err("The project copy did not match the linked skill.".to_string());
    }
    let rollback = parent.join(format!(".cnerd-link-{}", Uuid::new_v4()));
    fs::rename(&link_root, &rollback)
        .map_err(|error| format!("Could not preserve the current skill link: {error}"))?;
    if let Err(error) = fs::rename(&temporary, &link_root) {
        let _ = fs::rename(&rollback, &link_root);
        let _ = remove_path(&temporary);
        return Err(format!("Could not install the project skill copy: {error}"));
    }
    remove_directory_link(&rollback).map_err(|error| {
        format!("The project copy was created, but its temporary link remains: {error}")
    })?;

    Ok(ProjectSkillMutationResult {
        action: "materialized".to_string(),
        project_path: link_root.join("SKILL.md").to_string_lossy().to_string(),
        global_path: Some(source_root.to_string_lossy().to_string()),
        backup_path: Some(backup_record.to_string_lossy().to_string()),
        fingerprint: source_manifest.fingerprint,
    })
}

pub fn import(
    workspace_path: &str,
    scan_roots: &[String],
    source_path: &str,
    expected_fingerprint: &str,
    replace: bool,
    backup_root: &Path,
) -> Result<LibraryImportResult, String> {
    let candidate = reviewed_candidate(scan_roots, source_path, expected_fingerprint)?;
    if !candidate.valid {
        return Err("Fix the definition's required metadata before importing it.".to_string());
    }

    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let target = project_root.join(&candidate.destination_path);
    if !target.starts_with(&project_root) {
        return Err("The derived project destination is unsafe.".to_string());
    }

    let target_exists = match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(
                "A symbolic link occupies the project destination. Resolve it manually."
                    .to_string(),
            );
        }
        Ok(_) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => {
            return Err(format!(
                "The project destination could not be inspected: {error}"
            ));
        }
    };
    if target_exists {
        let target_manifest = manifest_for_item(&candidate.kind, &target)?;
        if target_manifest.fingerprint == candidate.fingerprint {
            return Ok(LibraryImportResult {
                target_path: target.to_string_lossy().to_string(),
                fingerprint: candidate.fingerprint,
                replaced: false,
                backup_path: None,
            });
        }
        if !replace {
            return Err(
                "The project has a modified version. Review and confirm replacement first."
                    .to_string(),
            );
        }
    }

    let parent = target
        .parent()
        .ok_or_else(|| "The project destination has no parent folder.".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("Could not create the project configuration folder: {error}"))?;
    let temp = parent.join(format!(".cnerd-import-{}", Uuid::new_v4()));
    copy_item(&candidate.kind, &candidate.source_path, &temp)?;
    let copied = manifest_for_item(&candidate.kind, &temp)?;
    if copied.fingerprint != candidate.fingerprint {
        let _ = remove_path(&temp);
        return Err("The copied definition did not match its reviewed fingerprint.".to_string());
    }

    let replaced = target_exists;
    let mut backup_path = None;
    if replaced {
        let backup_set = backup_root.join("library-imports").join(format!(
            "{}-{}",
            Utc::now().format("%Y%m%dT%H%M%SZ"),
            Uuid::new_v4()
        ));
        let backup_target = backup_set.join(&candidate.destination_path);
        copy_item(&candidate.kind, &target, &backup_target)
            .map_err(|error| format!("Replacement stopped because backup failed: {error}"))?;
        backup_path = Some(backup_target.to_string_lossy().to_string());

        let rollback = parent.join(format!(".cnerd-replaced-{}", Uuid::new_v4()));
        fs::rename(&target, &rollback)
            .map_err(|error| format!("Could not prepare the existing project item: {error}"))?;
        if let Err(error) = fs::rename(&temp, &target) {
            let _ = fs::rename(&rollback, &target);
            let _ = remove_path(&temp);
            return Err(format!("Could not install the reviewed item: {error}"));
        }
        remove_path(&rollback).map_err(|error| {
            format!("The item was installed, but its temporary replacement could not be removed: {error}")
        })?;
    } else if let Err(error) = fs::rename(&temp, &target) {
        let _ = remove_path(&temp);
        return Err(format!(
            "Could not add the reviewed item to the project: {error}"
        ));
    }

    Ok(LibraryImportResult {
        target_path: target.to_string_lossy().to_string(),
        fingerprint: candidate.fingerprint,
        replaced,
        backup_path,
    })
}

pub fn reviewed_source(
    scan_roots: &[String],
    source_path: &str,
    expected_fingerprint: &str,
) -> Result<PathBuf, String> {
    reviewed_candidate(scan_roots, source_path, expected_fingerprint)
        .map(|candidate| candidate.source_path)
}

fn reviewed_candidate(
    scan_roots: &[String],
    source_path: &str,
    expected_fingerprint: &str,
) -> Result<Candidate, String> {
    if scan_roots.is_empty() || scan_roots.len() > MAX_SCAN_ROOTS {
        return Err(
            "The scan-folder selection is no longer valid. Rescan the library.".to_string(),
        );
    }
    let approved_roots = scan_roots
        .iter()
        .filter_map(|root| fs::canonicalize(root).ok())
        .filter(|root| root.is_dir())
        .collect::<Vec<_>>();

    let requested_source = Path::new(source_path);
    let canonical_source = fs::canonicalize(requested_source)
        .map_err(|error| format!("The selected source is no longer available: {error}"))?;
    if !approved_roots
        .iter()
        .any(|root| canonical_source.starts_with(root))
    {
        return Err("The selected source is outside the reviewed scan folders.".to_string());
    }
    if fs::symlink_metadata(requested_source)
        .map_err(|error| format!("The selected source could not be inspected: {error}"))?
        .file_type()
        .is_symlink()
    {
        return Err("Symbolic-link sources cannot be imported.".to_string());
    }

    let definition_path = if canonical_source.is_dir() {
        canonical_source.join("SKILL.md")
    } else {
        canonical_source.clone()
    };
    let candidate = build_candidate(&definition_path)?.ok_or_else(|| {
        "The selected source is not a supported skill or agent definition.".to_string()
    })?;
    if candidate.source_path != canonical_source {
        return Err(
            "The selected source changed after it was reviewed. Rescan the library.".to_string(),
        );
    }
    if candidate.fingerprint != expected_fingerprint {
        return Err(
            "This definition changed after it was reviewed. Rescan and try again.".to_string(),
        );
    }
    Ok(candidate)
}

pub fn copy_to_managed_library(
    app_data_root: &Path,
    scan_roots: &[String],
    source_path: &str,
    expected_fingerprint: &str,
) -> Result<LibraryDefinitionMutationResult, String> {
    let managed_root = managed_global_root(app_data_root)?;
    let source = fs::canonicalize(source_path)
        .map_err(|error| format!("The selected source is no longer available: {error}"))?;
    if source.starts_with(&managed_root) {
        return Err("This definition is already in the CNERD Global Library.".to_string());
    }
    let managed_root_text = managed_root.to_string_lossy().to_string();
    let result = import(
        &managed_root_text,
        scan_roots,
        source_path,
        expected_fingerprint,
        false,
        app_data_root,
    )?;
    let copied_target = Path::new(&result.target_path);
    let copied_definition = if copied_target.join("SKILL.md").is_file() {
        copied_target.join("SKILL.md")
    } else {
        copied_target.to_path_buf()
    };
    let copied = build_candidate(&copied_definition)?
        .ok_or_else(|| "The copied definition could not be reloaded.".to_string())?;
    let catalog_id = (copied.kind == "skill").then(|| {
        let logical_name = copied
            .source_path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or(&copied.name);
        format!("managed:{logical_name}")
    });
    Ok(LibraryDefinitionMutationResult {
        action: "copied".to_string(),
        source_path: result.target_path,
        fingerprint: result.fingerprint,
        backup_path: result.backup_path,
        catalog_id,
    })
}

pub fn validate_managed_definition_draft(
    app_data_root: &Path,
    kind: &str,
    source_path: &str,
    expected_fingerprint: &str,
    contents: &str,
) -> Result<(), String> {
    let (candidate, definition_path) =
        managed_candidate(app_data_root, kind, source_path, expected_fingerprint)?;
    ensure_in_app_edit_size(&definition_path, contents)?;
    validate_definition_contents(&candidate.kind, &candidate.provider, contents)
}

pub fn save_managed_definition(
    app_data_root: &Path,
    kind: &str,
    source_path: &str,
    expected_fingerprint: &str,
    contents: &str,
) -> Result<LibraryDefinitionMutationResult, String> {
    let (candidate, definition_path) =
        managed_candidate(app_data_root, kind, source_path, expected_fingerprint)?;
    ensure_in_app_edit_size(&definition_path, contents)?;
    validate_definition_contents(&candidate.kind, &candidate.provider, contents)?;

    let backup_set = app_data_root.join("managed-library-backups").join(format!(
        "edit-{}-{}",
        Utc::now().format("%Y%m%dT%H%M%SZ"),
        Uuid::new_v4()
    ));
    let backup_target = backup_set.join(&candidate.destination_path);
    copy_item(&candidate.kind, &candidate.source_path, &backup_target).map_err(|error| {
        format!("The library definition was not changed because backup failed: {error}")
    })?;
    let backup_manifest = manifest_for_item(&candidate.kind, &backup_target)?;
    if backup_manifest.fingerprint != candidate.fingerprint {
        let _ = remove_path(&backup_set);
        return Err(
            "The library definition was not changed because its backup did not verify.".to_string(),
        );
    }

    let parent = definition_path
        .parent()
        .ok_or_else(|| "The managed definition has no parent folder.".to_string())?;
    let temporary = parent.join(format!(".cnerd-edit-{}", Uuid::new_v4()));
    fs::write(&temporary, contents.as_bytes())
        .map_err(|error| format!("Could not write the edited definition: {error}"))?;
    let rollback = parent.join(format!(".cnerd-original-{}", Uuid::new_v4()));
    fs::rename(&definition_path, &rollback).map_err(|error| {
        format!("Could not prepare the managed definition for editing: {error}")
    })?;
    if let Err(error) = fs::rename(&temporary, &definition_path) {
        let _ = fs::rename(&rollback, &definition_path);
        let _ = remove_path(&temporary);
        return Err(format!("Could not install the edited definition: {error}"));
    }
    if let Err(error) = remove_path(&rollback) {
        return Err(format!(
            "The definition was saved, but its temporary original could not be removed: {error}"
        ));
    }

    let updated = build_candidate(&definition_path)?
        .ok_or_else(|| "The saved file is no longer a supported definition.".to_string())?;
    if !updated.valid {
        return Err("The saved definition is missing required metadata.".to_string());
    }
    Ok(LibraryDefinitionMutationResult {
        action: "saved".to_string(),
        source_path: updated.source_path.to_string_lossy().to_string(),
        fingerprint: updated.fingerprint,
        backup_path: Some(backup_target.to_string_lossy().to_string()),
        catalog_id: (updated.kind == "skill").then(|| {
            let logical_name = updated
                .source_path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or(&updated.name);
            format!("managed:{logical_name}")
        }),
    })
}

pub fn duplicate_managed_skill(
    app_data_root: &Path,
    source_path: &str,
    expected_fingerprint: &str,
) -> Result<LibraryDefinitionMutationResult, String> {
    let (candidate, definition_path) =
        managed_candidate(app_data_root, "skill", source_path, expected_fingerprint)?;
    let source = candidate.source_path.clone();
    let parent = source
        .parent()
        .ok_or_else(|| "The managed skill has no parent folder.".to_string())?;
    let mut copy_number = 1_u32;
    let (logical_name, target) = loop {
        let suffix = if copy_number == 1 {
            "-copy".to_string()
        } else {
            format!("-copy-{copy_number}")
        };
        let keep = 64_usize.saturating_sub(suffix.len());
        let base = candidate
            .logical_name
            .chars()
            .take(keep)
            .collect::<String>()
            .trim_end_matches(&['-', '_'][..])
            .to_string();
        let name = format!("{base}{suffix}");
        let destination = parent.join(&name);
        match fs::symlink_metadata(&destination) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                break (name, destination);
            }
            Ok(_) => copy_number += 1,
            Err(error) => {
                return Err(format!(
                    "Could not inspect the duplicate skill destination: {error}"
                ));
            }
        }
        if copy_number > 1_000 {
            return Err("Choose a different name before duplicating this skill.".to_string());
        }
    };
    let temporary = parent.join(format!(".cnerd-duplicate-{}", Uuid::new_v4()));
    copy_directory(&source, &temporary)
        .map_err(|error| format!("Could not prepare the duplicate skill: {error}"))?;
    let current = fs::read_to_string(&definition_path)
        .map_err(|error| format!("Could not read the managed SKILL.md: {error}"))?;
    let updated = replace_skill_name(&current, &logical_name)?;
    validate_new_skill_proposal(&logical_name, &updated)?;
    if let Err(error) = fs::write(temporary.join("SKILL.md"), updated.as_bytes()) {
        let _ = remove_path(&temporary);
        return Err(format!("Could not name the duplicate skill: {error}"));
    }
    let manifest = match manifest_for_directory(&temporary) {
        Ok(manifest) => manifest,
        Err(error) => {
            let _ = remove_path(&temporary);
            return Err(format!(
                "The duplicate skill could not be verified: {error}"
            ));
        }
    };
    if let Err(error) = fs::rename(&temporary, &target) {
        let _ = remove_path(&temporary);
        return Err(format!(
            "Could not add the duplicate to the CNERD Library: {error}"
        ));
    }
    Ok(LibraryDefinitionMutationResult {
        action: "duplicated".to_string(),
        source_path: target.to_string_lossy().to_string(),
        fingerprint: manifest.fingerprint,
        backup_path: None,
        catalog_id: target
            .file_name()
            .and_then(|value| value.to_str())
            .map(|logical_name| format!("managed:{logical_name}")),
    })
}

pub fn delete_managed_skill(
    app_data_root: &Path,
    source_path: &str,
    expected_fingerprint: &str,
    project_paths: &[String],
) -> Result<LibraryDefinitionMutationResult, String> {
    let (candidate, _) =
        managed_candidate(app_data_root, "skill", source_path, expected_fingerprint)?;
    let source = candidate.source_path.clone();
    let mut links: Vec<PathBuf> = Vec::new();
    for workspace_path in project_paths {
        let Ok(project_root) = fs::canonicalize(workspace_path) else {
            continue;
        };
        let link = project_root.join(&candidate.destination_path);
        let Ok(metadata) = fs::symlink_metadata(&link) else {
            continue;
        };
        if metadata.file_type().is_symlink()
            && fs::canonicalize(&link).ok().as_deref() == Some(source.as_path())
        {
            links.push(link);
        }
    }
    let mut removed_links: Vec<PathBuf> = Vec::new();
    for link in &links {
        if let Err(error) = remove_directory_link(link) {
            for removed in removed_links {
                let _ = create_directory_link(&source, &removed);
            }
            return Err(format!(
                "The library skill was not deleted because a project link could not be removed: {error}"
            ));
        }
        removed_links.push(link.clone());
    }
    let backup_set = app_data_root.join("managed-library-backups").join(format!(
        "delete-{}-{}",
        Utc::now().format("%Y%m%dT%H%M%SZ"),
        Uuid::new_v4()
    ));
    let backup_target = backup_set.join(&candidate.destination_path);
    let backup_parent = backup_target
        .parent()
        .ok_or_else(|| "The managed skill backup path is invalid.".to_string())?;
    if let Err(error) = fs::create_dir_all(backup_parent) {
        for removed in removed_links {
            let _ = create_directory_link(&source, &removed);
        }
        return Err(format!(
            "The library skill was not deleted because its backup folder could not be created: {error}"
        ));
    }
    if let Err(error) = fs::rename(&source, &backup_target) {
        for removed in removed_links {
            let _ = create_directory_link(&source, &removed);
        }
        return Err(format!(
            "The library skill was not deleted because it could not be moved to a recoverable backup: {error}"
        ));
    }
    let backup_manifest = match manifest_for_directory(&backup_target) {
        Ok(manifest) => manifest,
        Err(error) => {
            let _ = fs::rename(&backup_target, &source);
            for removed in removed_links {
                let _ = create_directory_link(&source, &removed);
            }
            return Err(format!(
                "The library skill backup could not be verified: {error}"
            ));
        }
    };
    if backup_manifest.fingerprint != expected_fingerprint {
        let _ = fs::rename(&backup_target, &source);
        for removed in removed_links {
            let _ = create_directory_link(&source, &removed);
        }
        return Err("The library skill backup did not match the reviewed fingerprint.".to_string());
    }
    Ok(LibraryDefinitionMutationResult {
        action: "deleted".to_string(),
        source_path: source.to_string_lossy().to_string(),
        fingerprint: expected_fingerprint.to_string(),
        backup_path: Some(backup_target.to_string_lossy().to_string()),
        catalog_id: source
            .file_name()
            .and_then(|value| value.to_str())
            .map(|logical_name| format!("managed:{logical_name}")),
    })
}

pub(crate) fn replace_skill_name(contents: &str, logical_name: &str) -> Result<String, String> {
    let newline = if contents.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let trailing_newline = contents.ends_with('\n');
    let mut lines = contents.lines().map(str::to_string).collect::<Vec<_>>();
    if lines.first().map(|line| line.trim()) != Some("---") {
        return Err("The managed skill is missing YAML frontmatter.".to_string());
    }
    let end = lines
        .iter()
        .enumerate()
        .skip(1)
        .find_map(|(index, line)| (line.trim() == "---").then_some(index))
        .ok_or_else(|| "The managed skill frontmatter is not closed.".to_string())?;
    if let Some(index) = (1..end).find(|index| lines[*index].trim_start().starts_with("name:")) {
        let indentation = lines[index]
            .chars()
            .take_while(|character| character.is_whitespace())
            .collect::<String>();
        lines[index] = format!("{indentation}name: {logical_name}");
    } else {
        lines.insert(1, format!("name: {logical_name}"));
    }
    let mut updated = lines.join(newline);
    if trailing_newline {
        updated.push_str(newline);
    }
    Ok(updated)
}

fn managed_candidate(
    app_data_root: &Path,
    kind: &str,
    source_path: &str,
    expected_fingerprint: &str,
) -> Result<(Candidate, PathBuf), String> {
    if !matches!(kind, "agent" | "skill") {
        return Err("Choose a managed agent or skill definition.".to_string());
    }
    let managed_root = managed_global_root(app_data_root)?;
    let requested_source = Path::new(source_path);
    let source = fs::canonicalize(requested_source)
        .map_err(|error| format!("The managed definition is no longer available: {error}"))?;
    if !source.starts_with(&managed_root) || source == managed_root {
        return Err("Only definitions in the CNERD Global Library can be edited here.".to_string());
    }
    if fs::symlink_metadata(requested_source)
        .map_err(|error| format!("The managed definition could not be inspected: {error}"))?
        .file_type()
        .is_symlink()
    {
        return Err("Symbolic-link definitions cannot be edited here.".to_string());
    }
    let definition_path = if source.is_dir() {
        source.join("SKILL.md")
    } else {
        source.clone()
    };
    let candidate = build_candidate(&definition_path)?
        .ok_or_else(|| "The managed source is not a supported definition.".to_string())?;
    if candidate.kind != kind || candidate.source_path != source {
        return Err(
            "The managed definition changed after it was reviewed. Rescan and try again."
                .to_string(),
        );
    }
    if candidate.fingerprint != expected_fingerprint {
        return Err(
            "The managed definition changed after review. Rescan before editing.".to_string(),
        );
    }
    if !candidate.valid {
        return Err("Fix the definition's required metadata before editing it.".to_string());
    }
    Ok((candidate, definition_path))
}

fn ensure_in_app_edit_size(definition_path: &Path, contents: &str) -> Result<(), String> {
    let current_size = fs::metadata(definition_path)
        .map_err(|error| format!("The managed definition could not be inspected: {error}"))?
        .len();
    if current_size > MAX_PREVIEW_BYTES || contents.len() as u64 > MAX_PREVIEW_BYTES {
        return Err(format!(
            "Keep in-app definition edits under {} KB. Use a full file editor for larger definitions.",
            MAX_PREVIEW_BYTES / 1024
        ));
    }
    Ok(())
}

fn validate_definition_contents(kind: &str, provider: &str, contents: &str) -> Result<(), String> {
    if contents.as_bytes().len() as u64 > MAX_DEFINITION_BYTES {
        return Err(format!(
            "Keep definitions under {} KB.",
            MAX_DEFINITION_BYTES / 1024
        ));
    }
    if kind == "skill" {
        return validate_skill_contents(contents);
    }
    if provider == "codex" {
        if toml_string(contents, "name").is_none()
            || toml_string(contents, "description").is_none()
            || !toml_key_exists(contents, "developer_instructions")
        {
            return Err(
                "Codex agents require name, description, and developer_instructions before saving."
                    .to_string(),
            );
        }
        return Ok(());
    }
    if frontmatter_value(contents, "description").is_none() || !markdown_body_exists(contents) {
        return Err(
            "Claude agents require a description and instruction body before saving.".to_string(),
        );
    }
    Ok(())
}

fn scan_root(
    root: &Path,
    candidates: &mut Vec<Candidate>,
    warnings: &mut Vec<String>,
    truncated: &mut bool,
    scanned_directories: &mut usize,
    root_candidates: usize,
) {
    let mut stack = vec![(root.to_path_buf(), 0_usize)];
    let mut visited = BTreeSet::new();
    while let Some((directory, depth)) = stack.pop() {
        if candidates.len().saturating_sub(root_candidates) >= MAX_LIBRARY_ITEMS
            || *scanned_directories >= MAX_SCANNED_DIRECTORIES
        {
            *truncated = true;
            return;
        }
        if depth > MAX_SCAN_DEPTH {
            *truncated = true;
            continue;
        }
        let Ok(canonical) = fs::canonicalize(&directory) else {
            continue;
        };
        if !visited.insert(canonical) {
            continue;
        }
        *scanned_directories += 1;
        let entries = match sorted_entries(&directory) {
            Ok(entries) => entries,
            Err(error) => {
                push_warning(
                    warnings,
                    format!("Could not read {}: {error}", directory.to_string_lossy()),
                );
                continue;
            }
        };
        let mut children = Vec::new();
        for entry in entries {
            if entry
                .file_name()
                .to_string_lossy()
                .starts_with(".cnerd-master-")
            {
                continue;
            }
            let kind = match entry.file_type() {
                Ok(kind) => kind,
                Err(_) => continue,
            };
            if kind.is_symlink() {
                // A symlinked skill folder is safe to inspect as one leaf, but
                // arbitrary symlink trees are never followed recursively.
                let path = entry.path();
                if path.join("SKILL.md").is_file() {
                    match fs::canonicalize(&path).ok().and_then(|resolved| {
                        build_candidate(&resolved.join("SKILL.md")).transpose()
                    }) {
                        Some(Ok(candidate)) => candidates.push(candidate),
                        Some(Err(error)) => push_warning(
                            warnings,
                            format!("Skipped {}: {error}", path.to_string_lossy()),
                        ),
                        _ => {}
                    }
                }
                continue;
            }
            let path = entry.path();
            if kind.is_file() {
                match build_candidate(&path) {
                    Ok(Some(candidate)) => candidates.push(candidate),
                    Ok(None) => {}
                    Err(error) => push_warning(
                        warnings,
                        format!("Skipped {}: {error}", path.to_string_lossy()),
                    ),
                }
            } else if kind.is_dir() && !excluded_directory(&entry.file_name()) {
                children.push(path);
            }
            if candidates.len().saturating_sub(root_candidates) >= MAX_LIBRARY_ITEMS {
                *truncated = true;
                break;
            }
        }
        children.reverse();
        stack.extend(children.into_iter().map(|path| (path, depth + 1)));
    }
}

fn build_candidate(definition_path: &Path) -> Result<Option<Candidate>, String> {
    let Some((kind, provider, logical_name, source_path, destination_path)) =
        classify_definition(definition_path)
    else {
        return Ok(None);
    };
    let (content_preview, preview_truncated) = read_preview(definition_path)?;
    let manifest = manifest_for_item(&kind, &source_path)?;

    let (name, description, valid) = if kind == "skill" {
        let configured_name = frontmatter_value(&content_preview, "name");
        let description = frontmatter_value(&content_preview, "description");
        let valid = description.is_some() && markdown_body_exists(&content_preview);
        (
            configured_name.unwrap_or_else(|| logical_name.clone()),
            description
                .clone()
                .unwrap_or_else(|| "This skill is missing a description.".to_string()),
            valid,
        )
    } else if provider == "codex" {
        let configured_name = toml_string(&content_preview, "name");
        let description = toml_string(&content_preview, "description");
        let valid = configured_name.is_some()
            && description.is_some()
            && toml_key_exists(&content_preview, "developer_instructions");
        (
            configured_name.unwrap_or_else(|| logical_name.clone()),
            description.unwrap_or_else(|| "This agent is missing required metadata.".to_string()),
            valid,
        )
    } else {
        let configured_name = frontmatter_value(&content_preview, "name");
        let description = frontmatter_value(&content_preview, "description");
        let valid = description.is_some() && markdown_body_exists(&content_preview);
        (
            configured_name.unwrap_or_else(|| logical_name.clone()),
            description.unwrap_or_else(|| "This agent is missing a description.".to_string()),
            valid,
        )
    };

    Ok(Some(Candidate {
        kind,
        provider,
        logical_name,
        name,
        description,
        fingerprint: manifest.fingerprint,
        source_path,
        destination_path,
        content_preview,
        preview_truncated,
        valid,
        file_count: manifest.file_count,
        size_bytes: manifest.size_bytes,
        bundle_files: manifest.files,
    }))
}

fn classify_definition(path: &Path) -> Option<(String, String, String, PathBuf, PathBuf)> {
    if path.file_name()?.to_str()? == "SKILL.md" {
        let skill_root = path.parent()?;
        let skills_directory = skill_root.parent()?;
        let configured_namespace = if skills_directory.file_name()?.to_str()? == "skills" {
            skills_directory
                .parent()
                .and_then(Path::file_name)
                .and_then(|value| value.to_str())
                .and_then(provider_for_namespace)
        } else {
            None
        };
        let (provider, namespace) = match configured_namespace {
            Some("codex") => ("codex", ".codex"),
            Some("claude") => ("claude", ".claude"),
            Some(_) => ("shared", ".agents"),
            None => ("shared", ".agents"),
        };
        let logical_name = portable_skill_name(skill_root.file_name()?.to_str()?)?;
        return Some((
            "skill".to_string(),
            provider.to_string(),
            logical_name.clone(),
            fs::canonicalize(skill_root).ok()?,
            PathBuf::from(namespace).join("skills").join(logical_name),
        ));
    }

    let agents_directory = path.parent()?;
    if agents_directory.file_name()?.to_str()? != "agents" {
        return None;
    }
    let namespace = agents_directory.parent()?.file_name()?.to_str()?;
    let provider = match namespace {
        ".codex" if path.extension()?.to_str()? == "toml" => "codex",
        ".claude" if path.extension()?.to_str()? == "md" => "claude",
        _ => return None,
    };
    let logical_name = path.file_stem()?.to_str()?.to_string();
    if logical_name.is_empty() {
        return None;
    }
    Some((
        "agent".to_string(),
        provider.to_string(),
        logical_name,
        fs::canonicalize(path).ok()?,
        PathBuf::from(namespace)
            .join("agents")
            .join(path.file_name()?),
    ))
}

fn portable_skill_name(value: &str) -> Option<String> {
    let mut normalized = String::new();
    let mut previous_separator = false;
    for character in value.chars() {
        let next = if character.is_ascii_alphanumeric() {
            previous_separator = false;
            character.to_ascii_lowercase()
        } else if matches!(character, '-' | '_') {
            previous_separator = false;
            character
        } else if !previous_separator {
            previous_separator = true;
            '-'
        } else {
            continue;
        };
        normalized.push(next);
        if normalized.len() >= 64 {
            break;
        }
    }
    let normalized = normalized.trim_matches('-').to_string();
    (!normalized.is_empty()).then_some(normalized)
}

fn validate_skill_identifier(value: &str) -> Result<(), String> {
    if value.is_empty() || value.len() > 64 || portable_skill_name(value).as_deref() != Some(value)
    {
        return Err(
            "Skill names must use 1 to 64 lowercase letters, numbers, hyphens, or underscores."
                .to_string(),
        );
    }
    Ok(())
}

fn provider_for_namespace(namespace: &str) -> Option<&'static str> {
    match namespace {
        ".agents" => Some("shared"),
        ".codex" => Some("codex"),
        ".claude" => Some("claude"),
        _ => None,
    }
}

fn manifest_for_item(kind: &str, path: &Path) -> Result<BundleManifest, String> {
    if kind == "skill" {
        manifest_for_directory(path)
    } else {
        manifest_for_file(path)
    }
}

fn resolve_project_skill(
    workspace_path: &str,
    relative_path: &str,
) -> Result<ProjectSkillTarget, String> {
    let relative = Path::new(relative_path);
    let components = relative.components().collect::<Vec<_>>();
    if relative.is_absolute()
        || components.len() != 4
        || !matches!(components[0], Component::Normal(_))
        || !matches!(components[1], Component::Normal(_))
        || !matches!(components[2], Component::Normal(_))
        || !matches!(components[3], Component::Normal(_))
    {
        return Err("Only a project skill definition can be managed here.".to_string());
    }
    let namespace = components[0]
        .as_os_str()
        .to_str()
        .ok_or_else(|| "The skill namespace is not valid UTF-8.".to_string())?;
    if provider_for_namespace(namespace).is_none()
        || components[1].as_os_str() != "skills"
        || components[3].as_os_str() != "SKILL.md"
    {
        return Err("Only a project skill definition can be managed here.".to_string());
    }
    let logical_name = components[2]
        .as_os_str()
        .to_str()
        .ok_or_else(|| "The skill folder name is not valid UTF-8.".to_string())?;
    if logical_name.is_empty() {
        return Err("The skill folder name is missing.".to_string());
    }

    let project_root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("The open project could not be resolved: {error}"))?;
    let requested_definition = project_root.join(relative);
    let definition_metadata = fs::symlink_metadata(&requested_definition)
        .map_err(|error| format!("The project skill is no longer available: {error}"))?;
    if definition_metadata.file_type().is_symlink() || !definition_metadata.is_file() {
        return Err("Project skill definitions must be regular files.".to_string());
    }
    let requested_root = requested_definition
        .parent()
        .ok_or_else(|| "The project skill has no bundle folder.".to_string())?;
    let root_metadata = fs::symlink_metadata(requested_root)
        .map_err(|error| format!("The project skill bundle could not be inspected: {error}"))?;
    if root_metadata.file_type().is_symlink() || !root_metadata.is_dir() {
        return Err("Project skill bundles must be regular folders.".to_string());
    }
    let definition_path = fs::canonicalize(&requested_definition)
        .map_err(|error| format!("The project skill could not be resolved: {error}"))?;
    let skill_root = fs::canonicalize(requested_root)
        .map_err(|error| format!("The project skill bundle could not be resolved: {error}"))?;
    if !definition_path.starts_with(&project_root) || !skill_root.starts_with(&project_root) {
        return Err("The project skill resolves outside the open project.".to_string());
    }

    Ok(ProjectSkillTarget {
        skill_root,
        definition_path,
        relative_root: PathBuf::from(namespace).join("skills").join(logical_name),
        namespace: namespace.to_string(),
        logical_name: logical_name.to_string(),
    })
}

fn validate_skill_contents(contents: &str) -> Result<(), String> {
    if contents.as_bytes().len() as u64 > MAX_DEFINITION_BYTES {
        return Err(format!(
            "Keep SKILL.md under {} KB.",
            MAX_DEFINITION_BYTES / 1024
        ));
    }
    if frontmatter_value(contents, "description").is_none() {
        return Err("Add a description to the SKILL.md frontmatter before saving.".to_string());
    }
    if !markdown_body_exists(contents) {
        return Err(
            "Add skill instructions below the SKILL.md frontmatter before saving.".to_string(),
        );
    }
    Ok(())
}

fn backup_project_skill(
    target: &ProjectSkillTarget,
    backup_root: &Path,
    action: &str,
) -> Result<PathBuf, String> {
    let backup_set = backup_root.join("project-skill-backups").join(format!(
        "{}-{}-{}",
        action,
        Utc::now().format("%Y%m%dT%H%M%SZ"),
        Uuid::new_v4()
    ));
    let backup_target = backup_set.join(&target.relative_root);
    copy_directory(&target.skill_root, &backup_target).map_err(|error| {
        format!("The project skill was not changed because backup failed: {error}")
    })?;
    let original = manifest_for_directory(&target.skill_root)?;
    let backup = manifest_for_directory(&backup_target)?;
    if backup.fingerprint != original.fingerprint {
        let _ = remove_path(&backup_set);
        return Err(
            "The project skill was not changed because its backup did not verify.".to_string(),
        );
    }
    Ok(backup_target)
}

fn manifest_for_file(path: &Path) -> Result<BundleManifest, String> {
    let metadata = fs::symlink_metadata(path).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_file() {
        return Err("expected a regular file and symbolic links are not allowed".to_string());
    }
    if metadata.len() > MAX_DEFINITION_BYTES {
        return Err(format!(
            "definition exceeds the {} KB safety limit",
            MAX_DEFINITION_BYTES / 1024
        ));
    }
    let bytes = fs::read(path).map_err(|error| error.to_string())?;
    let mut hasher = Sha256::new();
    update_hash(&mut hasher, "definition", &bytes);
    Ok(BundleManifest {
        fingerprint: hex_digest(&hasher.finalize()),
        file_count: 1,
        size_bytes: metadata.len(),
        files: vec![LibraryBundleFile {
            path: path
                .file_name()
                .and_then(|value| value.to_str())
                .unwrap_or("definition")
                .to_string(),
            size_bytes: metadata.len(),
        }],
    })
}

fn manifest_for_directory(root: &Path) -> Result<BundleManifest, String> {
    let metadata = fs::symlink_metadata(root).map_err(|error| error.to_string())?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err("expected a regular directory and symbolic links are not allowed".to_string());
    }
    let mut files = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0_usize)];
    while let Some((directory, depth)) = stack.pop() {
        if depth > MAX_BUNDLE_DEPTH {
            return Err(format!(
                "bundle exceeds the depth limit of {MAX_BUNDLE_DEPTH}"
            ));
        }
        for entry in sorted_entries(&directory).map_err(|error| error.to_string())? {
            let kind = entry.file_type().map_err(|error| error.to_string())?;
            if kind.is_symlink() {
                return Err("bundle contains a symbolic link".to_string());
            }
            if kind.is_dir() {
                stack.push((entry.path(), depth + 1));
            } else if kind.is_file() {
                files.push(entry.path());
                if files.len() > MAX_BUNDLE_FILES {
                    return Err(format!(
                        "bundle exceeds the {MAX_BUNDLE_FILES}-file safety limit"
                    ));
                }
            }
        }
    }
    files.sort();
    let mut hasher = Sha256::new();
    let mut size_bytes = 0_u64;
    let mut bundle_files = Vec::with_capacity(files.len());
    for file in files {
        let metadata = fs::metadata(&file).map_err(|error| error.to_string())?;
        size_bytes = size_bytes.saturating_add(metadata.len());
        if size_bytes > MAX_BUNDLE_BYTES {
            return Err(format!(
                "bundle exceeds the {} MB safety limit",
                MAX_BUNDLE_BYTES / (1024 * 1024)
            ));
        }
        let relative = file
            .strip_prefix(root)
            .map_err(|_| "bundle path escaped its root".to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let bytes = fs::read(&file).map_err(|error| error.to_string())?;
        update_hash(&mut hasher, &relative, &bytes);
        bundle_files.push(LibraryBundleFile {
            path: relative,
            size_bytes: metadata.len(),
        });
    }
    Ok(BundleManifest {
        fingerprint: hex_digest(&hasher.finalize()),
        file_count: bundle_files.len(),
        size_bytes,
        files: bundle_files,
    })
}

fn copy_item(kind: &str, source: &Path, target: &Path) -> Result<(), String> {
    if kind == "skill" {
        copy_directory(source, target)
    } else {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        let metadata = fs::symlink_metadata(source).map_err(|error| error.to_string())?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err("agent source must be a regular file".to_string());
        }
        fs::copy(source, target).map_err(|error| error.to_string())?;
        Ok(())
    }
}

pub(crate) fn copy_directory(source: &Path, target: &Path) -> Result<(), String> {
    let manifest = manifest_for_directory(source)?;
    if manifest.file_count > MAX_BUNDLE_FILES || manifest.size_bytes > MAX_BUNDLE_BYTES {
        return Err("bundle exceeds the import safety limits".to_string());
    }
    fs::create_dir_all(target).map_err(|error| error.to_string())?;
    let mut stack = vec![(source.to_path_buf(), target.to_path_buf())];
    while let Some((source_directory, target_directory)) = stack.pop() {
        for entry in sorted_entries(&source_directory).map_err(|error| error.to_string())? {
            let kind = entry.file_type().map_err(|error| error.to_string())?;
            if kind.is_symlink() {
                return Err("bundle contains a symbolic link".to_string());
            }
            let destination = target_directory.join(entry.file_name());
            if kind.is_dir() {
                fs::create_dir_all(&destination).map_err(|error| error.to_string())?;
                stack.push((entry.path(), destination));
            } else if kind.is_file() {
                fs::copy(entry.path(), destination).map_err(|error| error.to_string())?;
            }
        }
    }
    Ok(())
}

#[cfg(unix)]
fn create_directory_link(source: &Path, target: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(source, target)
        .map_err(|error| format!("Could not link the skill into this project: {error}"))
}

#[cfg(windows)]
fn create_directory_link(source: &Path, target: &Path) -> Result<(), String> {
    std::os::windows::fs::symlink_dir(source, target).map_err(|error| {
        format!("Could not link the skill into this project. Windows may require Developer Mode: {error}")
    })
}

// Remove only the link itself; never recurse into the library target.
fn remove_directory_link(path: &Path) -> Result<(), std::io::Error> {
    if !fs::symlink_metadata(path)?.file_type().is_symlink() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Refusing to unlink a path that is not a symbolic link",
        ));
    }
    #[cfg(windows)]
    {
        fs::remove_dir(path)
    }
    #[cfg(unix)]
    {
        fs::remove_file(path)
    }
}

fn remove_path(path: &Path) -> Result<(), std::io::Error> {
    if path.is_dir() {
        fs::remove_dir_all(path)
    } else if path.exists() {
        fs::remove_file(path)
    } else {
        Ok(())
    }
}

fn read_preview(path: &Path) -> Result<(String, bool), String> {
    let metadata = fs::metadata(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    File::open(path)
        .map_err(|error| error.to_string())?
        .take(MAX_PREVIEW_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    let text = String::from_utf8(bytes).map_err(|_| "definition is not UTF-8 text".to_string())?;
    Ok((text, metadata.len() > MAX_PREVIEW_BYTES))
}

fn update_hash(hasher: &mut Sha256, relative: &str, bytes: &[u8]) {
    hasher.update((relative.len() as u64).to_le_bytes());
    hasher.update(relative.as_bytes());
    hasher.update((bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

fn hex_digest(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn identity_key(candidate: &Candidate) -> String {
    format!(
        "{}\u{0}{}\u{0}{}",
        candidate.kind,
        candidate.provider,
        candidate.logical_name.to_lowercase()
    )
}

fn sorted_entries(path: &Path) -> Result<Vec<fs::DirEntry>, std::io::Error> {
    let mut entries = fs::read_dir(path)?
        .filter_map(Result::ok)
        .collect::<Vec<_>>();
    entries.sort_by_key(|entry| entry.file_name());
    Ok(entries)
}

fn excluded_directory(name: &std::ffi::OsStr) -> bool {
    matches!(
        name.to_str(),
        Some(
            ".git"
                | "node_modules"
                | "target"
                | "dist"
                | "build"
                | ".next"
                | ".cache"
                | ".dart_tool"
                | ".venv"
                | "__pycache__"
                | "coverage"
                | "vendor"
                | "Pods"
                | ".turbo"
                | ".gradle"
                | "DerivedData"
        )
    )
}

fn push_warning(warnings: &mut Vec<String>, warning: String) {
    if warnings.len() < MAX_WARNINGS {
        warnings.push(warning);
    }
}

fn toml_key_exists(contents: &str, key: &str) -> bool {
    contents.lines().any(|line| {
        line.trim_start()
            .strip_prefix(key)
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    })
}

fn toml_string(contents: &str, key: &str) -> Option<String> {
    contents.lines().find_map(|line| {
        let rest = line.trim_start().strip_prefix(key)?;
        let raw = rest.trim_start().strip_prefix('=')?.trim();
        strip_quoted(raw)
    })
}

pub(crate) use crate::metadata::frontmatter_value;

fn strip_quoted(value: &str) -> Option<String> {
    for quote in ['"', '\''] {
        if value.starts_with(quote) && value.ends_with(quote) && value.len() >= 2 {
            return Some(value[1..value.len() - 1].trim().to_string());
        }
    }
    None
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directory_link_removal_preserves_targets_and_refuses_real_directories() {
        let root = std::env::temp_dir().join(format!("cnerd-unlink-{}", Uuid::new_v4()));
        let source = root.join("source");
        let link = root.join("link");
        fs::create_dir_all(&source).unwrap();
        fs::write(source.join("sentinel"), "preserve").unwrap();
        create_directory_link(&source, &link).unwrap();
        remove_directory_link(&link).unwrap();
        assert_eq!(
            fs::read_to_string(source.join("sentinel")).unwrap(),
            "preserve"
        );
        assert!(fs::symlink_metadata(&link).is_err());
        assert!(remove_directory_link(&source).is_err());
        fs::remove_file(source.join("sentinel")).unwrap();
        assert!(remove_directory_link(&source).is_err());
        create_directory_link(&source, &link).unwrap();
        fs::remove_dir(&source).unwrap();
        remove_directory_link(&link).unwrap();
        assert!(fs::symlink_metadata(&link).is_err());
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn unlink_rejects_traversal_and_a_namespace_link_outside_the_project() {
        let root = std::env::temp_dir().join(format!("cnerd-unlink-boundary-{}", Uuid::new_v4()));
        let app_data = root.join("app");
        let project = root.join("project");
        let outside = root.join("outside");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(outside.join("skills")).unwrap();
        let source = managed_global_root(&app_data).unwrap().join("review");
        fs::create_dir_all(&source).unwrap();
        fs::write(
            source.join("SKILL.md"),
            "---\nname: review\ndescription: Fixture\n---\nInspect.\n",
        )
        .unwrap();
        let outside_link = outside.join("skills/review");
        create_directory_link(&source, &outside_link).unwrap();
        fs::create_dir_all(root.join("skills")).unwrap();
        let traversal_link = root.join("skills/review");
        create_directory_link(&source, &traversal_link).unwrap();
        create_directory_link(&outside, &project.join(".codex")).unwrap();
        let workspace = project.to_str().unwrap();
        assert!(unlink_managed_skill(&app_data, workspace, "../skills/review/SKILL.md").is_err());
        assert!(
            unlink_managed_skill(&app_data, workspace, ".codex/skills/review/SKILL.md").is_err()
        );
        assert!(
            fs::symlink_metadata(&outside_link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(source.join("SKILL.md").is_file());
        assert!(
            fs::symlink_metadata(&traversal_link)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        remove_directory_link(&traversal_link).unwrap();
        remove_directory_link(&project.join(".codex")).unwrap();
        remove_directory_link(&outside_link).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reads_folded_skill_descriptions() {
        let contents = "---\nname: ui-review\ndescription: >-\n  Apply practical UI judgment whenever creating\n  or reviewing an interface.\n---\n# UI Review\n";
        assert_eq!(
            frontmatter_value(contents, "description").as_deref(),
            Some("Apply practical UI judgment whenever creating or reviewing an interface.")
        );
    }

    #[test]
    fn bundle_identity_includes_support_files_not_only_skill_text() {
        let definition = b"---\nname: review\ndescription: Review changes.\n---\n# Review\n";
        let first = skill_bundle_fingerprint_from_files(&[
            ("SKILL.md".to_string(), definition.to_vec()),
            ("references/checklist.md".to_string(), b"first".to_vec()),
        ]);
        let second = skill_bundle_fingerprint_from_files(&[
            ("SKILL.md".to_string(), definition.to_vec()),
            ("references/checklist.md".to_string(), b"second".to_vec()),
        ]);

        assert_ne!(first, second);
    }

    fn fixture_root(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!("cnerd-library-{label}-{}", Uuid::new_v4()))
    }

    #[test]
    fn discovers_standard_local_skill_roots_without_inventing_missing_folders() {
        let home_root = fixture_root("standard-roots");
        let codex_root = home_root.join(".codex/skills");
        let agents_root = home_root.join(".agents/skills");
        fs::create_dir_all(&codex_root).expect("create Codex skills root");
        fs::create_dir_all(&agents_root).expect("create shared skills root");

        let roots = standard_local_skill_roots(&home_root);

        assert_eq!(roots.len(), 2);
        assert!(
            roots.contains(
                &fs::canonicalize(&codex_root)
                    .expect("canonical Codex root")
                    .to_string_lossy()
                    .to_string()
            )
        );
        assert!(
            roots.contains(
                &fs::canonicalize(&agents_root)
                    .expect("canonical shared root")
                    .to_string_lossy()
                    .to_string()
            )
        );
        assert!(roots.iter().all(|root| !root.contains(".claude")));

        fs::remove_dir_all(home_root).expect("remove standard roots fixture");
    }

    #[test]
    fn merges_saved_and_standard_roots_while_reserving_the_managed_library() {
        let home_root = fixture_root("complete-standard-roots");
        let custom_root = home_root.join("custom-skills");
        let codex_root = home_root.join(".codex/skills");
        let agents_root = home_root.join(".agents/skills");
        let managed_root = home_root.join("managed-library");
        for root in [&custom_root, &codex_root, &agents_root, &managed_root] {
            fs::create_dir_all(root).expect("create scan root");
        }

        let roots = complete_skill_scan_roots(
            vec![
                custom_root.to_string_lossy().to_string(),
                agents_root.to_string_lossy().to_string(),
                managed_root.to_string_lossy().to_string(),
            ],
            &home_root,
            &managed_root,
        );
        let includes = |candidate: &Path| {
            roots
                .iter()
                .any(|root| fs::canonicalize(root).ok() == fs::canonicalize(candidate).ok())
        };
        let managed_text = managed_root.to_string_lossy().to_string();

        assert_eq!(roots.len(), 4);
        assert_eq!(roots.last(), Some(&managed_text));
        assert!(includes(&custom_root));
        assert!(includes(&codex_root));
        assert!(includes(&agents_root));

        fs::remove_dir_all(home_root).expect("remove complete roots fixture");
    }

    #[test]
    fn creates_a_managed_skill_and_optionally_copies_it_to_the_project() {
        let app_data_root = fixture_root("new-skill-data");
        let project_root = fixture_root("new-skill-project");
        fs::create_dir_all(&app_data_root).expect("create app data fixture");
        fs::create_dir_all(&project_root).expect("create project fixture");
        let contents = "---\nname: release-proof\ndescription: Validate release artifacts before shipping.\n---\n# Release proof\n\nVerify every required artifact.\n";

        let result = create_managed_skill(
            &app_data_root,
            project_root.to_str().expect("project path"),
            "release-proof",
            contents,
            true,
        )
        .expect("create managed skill");

        assert_eq!(
            fs::read_to_string(&result.library_path).expect("read managed skill"),
            contents
        );
        let project_path = result.project_path.expect("project copy path");
        assert_eq!(
            fs::read_to_string(&project_path).expect("read project skill copy"),
            contents
        );
        assert!(
            !fs::symlink_metadata(
                PathBuf::from(&project_path)
                    .parent()
                    .expect("project bundle")
            )
            .expect("project copy metadata")
            .file_type()
            .is_symlink()
        );
        assert!(!result.fingerprint.is_empty());
        assert!(
            create_managed_skill(
                &app_data_root,
                project_root.to_str().expect("project path"),
                "release-proof",
                contents,
                false,
            )
            .expect_err("duplicate skill should fail")
            .contains("already exists")
        );

        fs::remove_dir_all(app_data_root).expect("remove app data fixture");
        fs::remove_dir_all(project_root).expect("remove project fixture");
    }

    #[test]
    fn duplicates_complete_managed_bundles_and_deletes_them_with_link_cleanup() {
        let app_data_root = fixture_root("duplicate-delete-data");
        let project_one = fixture_root("duplicate-delete-project-one");
        let project_two = fixture_root("duplicate-delete-project-two");
        fs::create_dir_all(&app_data_root).expect("create app data fixture");
        fs::create_dir_all(&project_one).expect("create first project fixture");
        fs::create_dir_all(&project_two).expect("create second project fixture");
        let contents = "---\nname: release-proof\ndescription: Validate release artifacts before shipping.\n---\n# Release proof\n";
        let created = create_managed_skill(
            &app_data_root,
            project_one.to_str().expect("first project path"),
            "release-proof",
            contents,
            true,
        )
        .expect("create managed skill");
        let source = PathBuf::from(&created.library_path)
            .parent()
            .expect("managed bundle")
            .to_path_buf();
        fs::create_dir_all(source.join("agents")).expect("create bundle metadata folder");
        fs::write(
            source.join("agents/openai.yaml"),
            "interface:\n  display_name: Release Proof\n",
        )
        .expect("write bundle metadata");
        let refreshed = build_candidate(&source.join("SKILL.md"))
            .expect("read refreshed bundle")
            .expect("managed candidate");
        link_managed_skill(
            &app_data_root,
            project_two.to_str().expect("second project path"),
            source.to_str().expect("managed source path"),
            &refreshed.fingerprint,
        )
        .expect("link second project");

        let duplicated = duplicate_managed_skill(
            &app_data_root,
            source.to_str().expect("managed source path"),
            &refreshed.fingerprint,
        )
        .expect("duplicate managed skill");
        let duplicate_root = PathBuf::from(&duplicated.source_path);
        assert!(duplicate_root.join("agents/openai.yaml").is_file());
        assert!(
            fs::read_to_string(duplicate_root.join("SKILL.md"))
                .expect("read duplicate")
                .contains("name: release-proof-copy")
        );

        let deleted = delete_managed_skill(
            &app_data_root,
            source.to_str().expect("managed source path"),
            &refreshed.fingerprint,
            &[
                project_one.to_string_lossy().to_string(),
                project_two.to_string_lossy().to_string(),
            ],
        )
        .expect("delete managed skill");
        assert!(!source.exists());
        assert!(project_one.join(".agents/skills/release-proof").exists());
        assert!(!project_two.join(".agents/skills/release-proof").exists());
        let backup = PathBuf::from(deleted.backup_path.expect("verified delete backup"));
        assert!(backup.join("SKILL.md").is_file());
        assert!(backup.join("agents/openai.yaml").is_file());
        assert!(duplicate_root.join("SKILL.md").is_file());

        fs::remove_dir_all(app_data_root).expect("remove app data fixture");
        fs::remove_dir_all(project_one).expect("remove first project fixture");
        fs::remove_dir_all(project_two).expect("remove second project fixture");
    }

    #[test]
    fn rejects_a_new_skill_when_the_folder_and_frontmatter_names_differ() {
        let contents =
            "---\nname: other-name\ndescription: Validate releases.\n---\n# Release proof\n";
        assert!(
            validate_new_skill_proposal("release-proof", contents)
                .expect_err("mismatched name should fail")
                .contains("must match")
        );
    }

    #[test]
    fn collapses_exact_copies_and_keeps_modified_variants() {
        let scan_root = fixture_root("scan");
        let project_root = fixture_root("project");
        for project in ["one", "two", "three"] {
            fs::create_dir_all(scan_root.join(project).join(".agents/skills/review"))
                .expect("create skill fixture");
        }
        fs::create_dir_all(&project_root).expect("create project fixture");
        let first = "---\nname: review\ndescription: Review changes.\n---\n# Review\n";
        let changed = "---\nname: review\ndescription: Review changes carefully.\n---\n# Review\n";
        fs::write(scan_root.join("one/.agents/skills/review/SKILL.md"), first)
            .expect("write first skill");
        fs::write(scan_root.join("two/.agents/skills/review/SKILL.md"), first)
            .expect("write duplicate skill");
        for project in ["one", "two"] {
            fs::create_dir_all(
                scan_root
                    .join(project)
                    .join(".agents/skills/review/references"),
            )
            .expect("create exact-copy reference folder");
            fs::write(
                scan_root
                    .join(project)
                    .join(".agents/skills/review/references/checklist.md"),
                "# Checklist\n",
            )
            .expect("write exact-copy bundle file");
        }
        fs::write(
            scan_root.join("three/.agents/skills/review/SKILL.md"),
            changed,
        )
        .expect("write variant skill");

        let inventory = scan(
            "project",
            project_root.to_str().expect("project path"),
            &[scan_root.to_string_lossy().to_string()],
        )
        .expect("scan library");
        assert_eq!(inventory.items.len(), 2);
        assert_eq!(inventory.exact_copy_count, 1);
        assert_eq!(inventory.variant_group_count, 1);
        assert!(inventory.items.iter().all(|item| item.variant_count == 2));
        assert!(
            inventory
                .items
                .iter()
                .any(|item| item.source_locations.len() == 2)
        );
        assert!(inventory.items.iter().any(|item| {
            item.bundle_files
                .iter()
                .any(|file| file.path == "references/checklist.md")
        }));

        fs::remove_dir_all(scan_root).expect("remove scan fixture");
        fs::remove_dir_all(project_root).expect("remove project fixture");
    }

    #[test]
    fn reports_linked_projects_separately_from_independent_copies() {
        let scan_root = fixture_root("usage-source");
        let linked_project = fixture_root("usage-linked");
        let copied_project = fixture_root("usage-copied");
        let source = scan_root.join(".agents/skills/review");
        fs::create_dir_all(&source).expect("create source skill");
        fs::create_dir_all(linked_project.join(".agents/skills"))
            .expect("create linked project skills folder");
        fs::create_dir_all(copied_project.join(".agents/skills"))
            .expect("create copied project skills folder");
        fs::write(
            source.join("SKILL.md"),
            "---\nname: review\ndescription: Review changes.\n---\n# Review\n",
        )
        .expect("write source skill");
        create_directory_link(&source, &linked_project.join(".agents/skills/review"))
            .expect("link project skill");
        copy_directory(&source, &copied_project.join(".agents/skills/review"))
            .expect("copy project skill");

        let mut inventory = scan(
            "linked",
            linked_project.to_str().expect("linked project path"),
            &[scan_root.to_string_lossy().to_string()],
        )
        .expect("scan library");
        attach_project_usages(
            &mut inventory,
            &[
                (
                    "linked".to_string(),
                    "Linked project".to_string(),
                    linked_project.to_string_lossy().to_string(),
                ),
                (
                    "copied".to_string(),
                    "Copied project".to_string(),
                    copied_project.to_string_lossy().to_string(),
                ),
            ],
        );

        let item = inventory.items.first().expect("library item");
        assert_eq!(item.project_state, "linked");
        assert_eq!(item.project_usages.len(), 2);
        assert!(item.project_usages.iter().any(|usage| {
            usage.project_name == "Linked project" && usage.relationship == "linked"
        }));
        assert!(item.project_usages.iter().any(|usage| {
            usage.project_name == "Copied project" && usage.relationship == "copy"
        }));

        fs::remove_dir_all(scan_root).expect("remove source fixture");
        fs::remove_dir_all(linked_project).expect("remove linked project fixture");
        fs::remove_dir_all(copied_project).expect("remove copied project fixture");
    }

    #[test]
    fn imports_and_backs_up_a_modified_skill() {
        let scan_root = fixture_root("source");
        let project_root = fixture_root("target");
        let backup_root = fixture_root("backup");
        fs::create_dir_all(scan_root.join(".claude/skills/review")).expect("create source skill");
        fs::create_dir_all(project_root.join(".claude/skills/review"))
            .expect("create target skill");
        fs::write(
            scan_root.join(".claude/skills/review/SKILL.md"),
            "---\ndescription: New review.\n---\n# New\n",
        )
        .expect("write source skill");
        fs::write(
            project_root.join(".claude/skills/review/SKILL.md"),
            "---\ndescription: Old review.\n---\n# Old\n",
        )
        .expect("write target skill");

        let inventory = scan(
            "project",
            project_root.to_str().expect("project path"),
            &[scan_root.to_string_lossy().to_string()],
        )
        .expect("scan library");
        let item = inventory.items.first().expect("library item");
        assert_eq!(item.project_state, "modified");
        let result = import(
            project_root.to_str().expect("project path"),
            &inventory.scan_roots,
            &item.source_path,
            &item.fingerprint,
            true,
            &backup_root,
        )
        .expect("replace project skill");
        assert!(result.replaced);
        let backup = result.backup_path.expect("backup path");
        assert!(Path::new(&backup).join("SKILL.md").is_file());
        assert!(
            fs::read_to_string(project_root.join(".claude/skills/review/SKILL.md"))
                .expect("read installed skill")
                .contains("New review")
        );

        fs::remove_dir_all(scan_root).expect("remove scan fixture");
        fs::remove_dir_all(project_root).expect("remove project fixture");
        fs::remove_dir_all(backup_root).expect("remove backup fixture");
    }

    #[test]
    fn rejects_stale_fingerprints() {
        let scan_root = fixture_root("stale-source");
        let project_root = fixture_root("stale-target");
        let backup_root = fixture_root("stale-backup");
        fs::create_dir_all(scan_root.join(".codex/agents")).expect("create source agents");
        fs::create_dir_all(&project_root).expect("create project");
        fs::write(
            scan_root.join(".codex/agents/reviewer.toml"),
            "name = \"reviewer\"\ndescription = \"Review.\"\ndeveloper_instructions = \"Check.\"\n",
        )
        .expect("write agent");
        let inventory = scan(
            "project",
            project_root.to_str().expect("project path"),
            &[scan_root.to_string_lossy().to_string()],
        )
        .expect("scan library");
        let item = inventory.items.first().expect("library item");
        fs::write(
            &item.source_path,
            "name = \"reviewer\"\ndescription = \"Changed.\"\ndeveloper_instructions = \"Check.\"\n",
        )
        .expect("change source");
        let error = import(
            project_root.to_str().expect("project path"),
            &inventory.scan_roots,
            &item.source_path,
            &item.fingerprint,
            false,
            &backup_root,
        )
        .expect_err("stale source must fail");
        assert!(error.contains("changed after it was reviewed"));

        fs::remove_dir_all(scan_root).expect("remove scan fixture");
        fs::remove_dir_all(project_root).expect("remove project fixture");
    }

    #[test]
    fn edits_and_deletes_only_project_skills_with_verified_backups() {
        let project_root = fixture_root("managed-project");
        let backup_root = fixture_root("managed-backups");
        let global_root = fixture_root("unrelated-global");
        fs::create_dir_all(project_root.join(".agents/skills/review"))
            .expect("create project skill");
        fs::create_dir_all(global_root.join(".agents/skills/review"))
            .expect("create unrelated global skill");
        let original = "---\nname: review\ndescription: Review changes.\n---\n# Review\n";
        let edited =
            "---\nname: review\ndescription: Review changes carefully.\n---\n# Review carefully\n";
        fs::write(
            project_root.join(".agents/skills/review/SKILL.md"),
            original,
        )
        .expect("write project skill");
        fs::write(global_root.join(".agents/skills/review/SKILL.md"), original)
            .expect("write global skill");

        let saved = save_project_skill(
            project_root.to_str().expect("project path"),
            ".agents/skills/review/SKILL.md",
            edited,
            &backup_root,
        )
        .expect("save project skill");
        assert_eq!(saved.action, "saved");
        assert!(
            Path::new(saved.backup_path.as_deref().expect("edit backup path"))
                .join("SKILL.md")
                .is_file()
        );
        assert!(
            fs::read_to_string(project_root.join(".agents/skills/review/SKILL.md"))
                .expect("read edited skill")
                .contains("carefully")
        );

        let unsafe_delete = delete_project_skill(
            project_root.to_str().expect("project path"),
            "../../unrelated-global/.agents/skills/review/SKILL.md",
            &backup_root,
        )
        .expect_err("outside path must be rejected");
        assert!(unsafe_delete.contains("Only a project skill"));
        assert!(global_root.join(".agents/skills/review/SKILL.md").is_file());

        let deleted = delete_project_skill(
            project_root.to_str().expect("project path"),
            ".agents/skills/review/SKILL.md",
            &backup_root,
        )
        .expect("delete project skill");
        assert_eq!(deleted.action, "deleted");
        assert!(
            Path::new(deleted.backup_path.as_deref().expect("delete backup path"))
                .join("SKILL.md")
                .is_file()
        );
        assert!(!project_root.join(".agents/skills/review").exists());
        assert!(global_root.join(".agents/skills/review/SKILL.md").is_file());

        fs::remove_dir_all(project_root).expect("remove project fixture");
        fs::remove_dir_all(backup_root).expect("remove backup fixture");
        fs::remove_dir_all(global_root).expect("remove global fixture");
    }

    #[test]
    fn moves_a_verified_project_skill_into_the_managed_global_library() {
        let project_root = fixture_root("move-project");
        let app_data_root = fixture_root("move-app-data");
        fs::create_dir_all(project_root.join(".codex/skills/review"))
            .expect("create project skill");
        fs::create_dir_all(&app_data_root).expect("create app data");
        fs::write(
            project_root.join(".codex/skills/review/SKILL.md"),
            "---\nname: review\ndescription: Review changes.\n---\n# Review\n",
        )
        .expect("write project skill");

        let moved = move_project_skill_to_global(
            project_root.to_str().expect("project path"),
            ".codex/skills/review/SKILL.md",
            &app_data_root,
        )
        .expect("move project skill");
        let global_path = moved.global_path.expect("global path");
        assert_eq!(moved.action, "moved");
        assert!(Path::new(&global_path).join("SKILL.md").is_file());
        assert!(
            Path::new(moved.backup_path.as_deref().expect("move backup path"))
                .join("SKILL.md")
                .is_file()
        );
        assert!(
            fs::symlink_metadata(project_root.join(".codex/skills/review"))
                .expect("inspect project link")
                .file_type()
                .is_symlink()
        );

        let inventory = scan(
            "project",
            project_root.to_str().expect("project path"),
            &[managed_global_root(&app_data_root)
                .expect("managed root")
                .to_string_lossy()
                .to_string()],
        )
        .expect("scan managed library");
        let item = inventory.items.first().expect("global item");
        assert_eq!(item.scope, "global");
        assert_eq!(item.project_state, "linked");
        assert_eq!(item.source_locations[0].scope, "global");

        let unlinked = unlink_managed_skill(
            &app_data_root,
            project_root.to_str().expect("project path"),
            ".codex/skills/review/SKILL.md",
        )
        .expect("unlink managed skill");
        assert_eq!(unlinked.action, "unlinked");
        assert!(!project_root.join(".codex/skills/review").exists());
        assert!(Path::new(&global_path).join("SKILL.md").is_file());

        fs::remove_dir_all(project_root).expect("remove project fixture");
        fs::remove_dir_all(app_data_root).expect("remove app data fixture");
    }

    #[test]
    fn copies_and_saves_only_managed_library_definitions_with_verified_backups() {
        let external_root = fixture_root("managed-copy-source");
        let app_data_root = fixture_root("managed-copy-app-data");
        fs::create_dir_all(external_root.join(".agents/skills/review"))
            .expect("create external skill");
        fs::create_dir_all(&app_data_root).expect("create app data");
        let original =
            "---\nname: review\ndescription: Review changes.\n---\n# Review\nCheck the diff.\n";
        let edited = "---\nname: review\ndescription: Review changes carefully.\n---\n# Review\nCheck the diff and tests.\n";
        fs::write(
            external_root.join(".agents/skills/review/SKILL.md"),
            original,
        )
        .expect("write external skill");
        let inventory = scan(
            "project",
            external_root.to_str().expect("project path"),
            &[external_root.to_string_lossy().to_string()],
        )
        .expect("scan external skill");
        let item = inventory.items.first().expect("external item");

        let copied = copy_to_managed_library(
            &app_data_root,
            &inventory.scan_roots,
            &item.source_path,
            &item.fingerprint,
        )
        .expect("copy to managed library");
        assert_eq!(copied.action, "copied");
        assert_eq!(copied.catalog_id.as_deref(), Some("managed:review"));
        let managed_root = managed_global_root(&app_data_root).expect("managed root");
        assert!(Path::new(&copied.source_path).starts_with(&managed_root));

        let saved = save_managed_definition(
            &app_data_root,
            "skill",
            &copied.source_path,
            &copied.fingerprint,
            edited,
        )
        .expect("save managed definition");
        assert_eq!(saved.action, "saved");
        assert_ne!(saved.fingerprint, copied.fingerprint);
        assert!(
            Path::new(saved.backup_path.as_deref().expect("verified backup"))
                .join("SKILL.md")
                .is_file()
        );
        assert!(
            fs::read_to_string(Path::new(&saved.source_path).join("SKILL.md"))
                .expect("read saved definition")
                .contains("diff and tests")
        );

        fs::remove_dir_all(external_root).expect("remove external fixture");
        fs::remove_dir_all(app_data_root).expect("remove app data fixture");
    }

    #[test]
    fn refuses_to_edit_a_definition_outside_the_managed_library() {
        let external_root = fixture_root("managed-edit-outside");
        let app_data_root = fixture_root("managed-edit-app-data");
        fs::create_dir_all(external_root.join(".codex/agents"))
            .expect("create external agent folder");
        fs::create_dir_all(&app_data_root).expect("create app data");
        fs::write(
            external_root.join(".codex/agents/reviewer.toml"),
            "name = \"reviewer\"\ndescription = \"Review changes.\"\ndeveloper_instructions = \"Check carefully.\"\n",
        )
        .expect("write external agent");
        let inventory = scan(
            "project",
            external_root.to_str().expect("project path"),
            &[external_root.to_string_lossy().to_string()],
        )
        .expect("scan external agent");
        let item = inventory.items.first().expect("external item");

        let error = save_managed_definition(
            &app_data_root,
            "agent",
            &item.source_path,
            &item.fingerprint,
            &item.content_preview,
        )
        .expect_err("external definitions must not be editable");
        assert!(error.contains("Only definitions in the CNERD Global Library"));

        fs::remove_dir_all(external_root).expect("remove external fixture");
        fs::remove_dir_all(app_data_root).expect("remove app data fixture");
    }

    #[cfg(unix)]
    #[test]
    fn materializes_a_linked_skill_without_changing_the_global_source() {
        use std::os::unix::fs::symlink;

        let project_root = fixture_root("materialize-project");
        let source_root = fixture_root("materialize-source");
        let backup_root = fixture_root("materialize-backups");
        fs::create_dir_all(project_root.join(".agents/skills")).expect("create skill parent");
        fs::create_dir_all(&source_root).expect("create source skill");
        fs::write(
            source_root.join("SKILL.md"),
            "---\nname: linked-review\ndescription: Review a linked skill.\n---\n# Linked Review\n",
        )
        .expect("write source skill");
        let project_link = project_root.join(".agents/skills/linked-review");
        symlink(&source_root, &project_link).expect("create project skill link");

        let result = materialize_linked_project_skill(
            project_root.to_str().expect("utf8 project path"),
            ".agents/skills/linked-review/SKILL.md",
            &backup_root,
        )
        .expect("materialize project copy");
        assert_eq!(result.action, "materialized");
        assert!(project_link.is_dir());
        assert!(
            !fs::symlink_metadata(&project_link)
                .expect("inspect project copy")
                .file_type()
                .is_symlink()
        );
        assert!(source_root.join("SKILL.md").is_file());
        assert!(Path::new(result.backup_path.as_deref().expect("backup record")).is_file());

        fs::remove_dir_all(project_root).expect("remove project fixture");
        fs::remove_dir_all(source_root).expect("remove source fixture");
        fs::remove_dir_all(backup_root).expect("remove backup fixture");
    }
}
