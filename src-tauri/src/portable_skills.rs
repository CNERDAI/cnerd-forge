//! Project-owned skill setup. Preview and apply share the same bounded, deterministic plan.
//! Existing bundles are authoritative: this workflow never replaces a skill directory.
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::{project_setup, skill_library};

const START: &str = "<!-- cnerd:project-skills:start -->";
const END: &str = "<!-- cnerd:project-skills:end -->";
const SKILL_ROOTS: [&str; 3] = [".agents/skills", ".claude/skills", ".codex/skills"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetupSkill {
    pub name: String,
    pub description: String,
    pub reason: String,
    pub state: String,
    pub selected: bool,
    pub recommendation_kind: String,
    pub existing_paths: Vec<String>,
    pub add_paths: Vec<String>,
    pub fingerprint: String,
    pub issue: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidanceChange {
    pub path: String,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillSetupPreview {
    pub workspace_path: String,
    pub project_kind: String,
    pub existing_guidance: Vec<String>,
    pub existing_agent_count: usize,
    pub skills: Vec<SetupSkill>,
    pub guidance: Vec<GuidanceChange>,
    pub warnings: Vec<String>,
    pub fingerprint: String,
}

pub struct RecommendedSkill {
    pub name: String,
    pub description: String,
    pub reason: String,
    pub source: PathBuf,
    pub fingerprint: String,
}

struct Plan {
    preview: SkillSetupPreview,
    sources: BTreeMap<String, PathBuf>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogSkill {
    name: String,
    description: String,
    core: bool,
    version: String,
}
#[derive(Deserialize)]
struct Catalog {
    skills: Vec<CatalogSkill>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

pub(crate) fn verify_project_skill(root: &Path, definition: &str) -> Result<(), String> {
    let path = safe_path(root, definition)?;
    let directory = path.parent().ok_or("Invalid skill path")?;
    skill_library::skill_bundle_fingerprint(directory)?;
    let name = directory
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or("Invalid skill name")?;
    let receipt = read_guidance(root, ".cnerd/portable-skills.json")?;
    if !receipt.is_empty() {
        let receipt: serde_json::Value =
            serde_json::from_str(&receipt).map_err(|_| "Invalid project skill source record")?;
        if let Some(files) = receipt["skills"][name]["files"].as_array() {
            for file in files {
                let relative = directory
                    .strip_prefix(root)
                    .map_err(|_| "Skill is outside the project")?;
                let required = safe_path(
                    root,
                    &format!(
                        "{}/{}",
                        relative.to_string_lossy(),
                        file.as_str().ok_or("Invalid skill source file record")?
                    ),
                )?;
                if !required.is_file() {
                    return Err(format!("Missing supporting file: {}", required.display()));
                }
            }
        }
    }
    Ok(())
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 64
        && name
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-' || c == b'_')
}

/// Check every ancestor, including absent destinations, before touching project files.
fn safe_path(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let mut path = root.to_path_buf();
    let parts = Path::new(relative).components().collect::<Vec<_>>();
    for (index, part) in parts.iter().enumerate() {
        let Component::Normal(part) = part else {
            return Err("Invalid project-relative path.".into());
        };
        path.push(part);
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.file_type().is_symlink() => {
                return Err(format!(
                    "{} is a symbolic link; review it before portable setup.",
                    path.display()
                ));
            }
            Ok(meta) if index + 1 < parts.len() && !meta.is_dir() => {
                return Err(format!("{} is not a directory.", path.display()));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(path)
}

fn read_guidance(root: &Path, relative: &str) -> Result<String, String> {
    let path = safe_path(root, relative)?;
    match fs::metadata(&path) {
        Ok(meta) if !meta.is_file() || meta.len() > 256 * 1024 => {
            return Err(format!(
                "{relative} is not a regular instruction file under 256 KB."
            ));
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(String::new()),
        Err(error) => return Err(error.to_string()),
        _ => {}
    }
    fs::read_to_string(path).map_err(|error| error.to_string())
}

fn merge_guidance(before: &str, body: &str) -> Result<String, String> {
    let block = format!("{START}\n{body}\n{END}");
    let starts = before.match_indices(START).collect::<Vec<_>>();
    let ends = before.match_indices(END).collect::<Vec<_>>();
    match (starts.as_slice(), ends.as_slice()) {
        ([], []) => Ok(format!(
            "{before}{}{block}\n",
            if before.is_empty() || before.ends_with("\n\n") {
                ""
            } else if before.ends_with('\n') {
                "\n"
            } else {
                "\n\n"
            }
        )),
        ([(start, _)], [(end, _)]) if start < end => Ok(format!(
            "{}{}{}",
            &before[..*start],
            block,
            &before[*end + END.len()..]
        )),
        _ => Err(
            "The CNerd Forge skill section has conflicting markers. Review it before setup.".into(),
        ),
    }
}

fn skill_rule(name: &str) -> &str {
    match name {
        "context-efficiency" => {
            "Use targeted local evidence and load only relevant context; do not resend unchanged material."
        }
        "minimal-change" => {
            "Keep implementation scoped, reuse existing capabilities, and preserve unrelated work."
        }
        "operation-integrity" | "operational-integrity" => {
            "Verify consequential actions and report observed results, recovery, and remaining limitations."
        }
        "understand-first" => {
            "Before substantial uncertain work, align on the outcome and ask only direction-changing questions. Do not reopen alignment after approval unless the goal materially changes."
        }
        "common-sense-ui" => {
            "Apply when creating, changing, or reviewing user-visible interfaces; verify the rendered result."
        }
        _ => "Apply when the skill description matches the requested work.",
    }
}

#[cfg(test)]
fn preview(
    workspace: &str,
    bundled_root: &Path,
    selected: Option<&[String]>,
) -> Result<SkillSetupPreview, String> {
    preview_recommended(workspace, bundled_root, selected, &[])
}

pub fn preview_recommended(
    workspace: &str,
    bundled_root: &Path,
    selected: Option<&[String]>,
    recommended: &[RecommendedSkill],
) -> Result<SkillSetupPreview, String> {
    Ok(plan(workspace, bundled_root, selected, recommended)?.preview)
}

fn plan(
    workspace: &str,
    bundled_root: &Path,
    selected: Option<&[String]>,
    recommended: &[RecommendedSkill],
) -> Result<Plan, String> {
    let root = fs::canonicalize(workspace).map_err(|error| error.to_string())?;
    if !root.is_dir() {
        return Err("Choose a project directory.".into());
    }
    // Never let an external skill-root link masquerade as project ownership.
    for relative in SKILL_ROOTS {
        safe_path(&root, relative)?;
    }
    let inventory = project_setup::inspect("preview", workspace, None)?;
    let receipt_before = read_guidance(&root, ".cnerd/portable-skills.json")?;
    let mut receipt: serde_json::Value = if receipt_before.is_empty() {
        serde_json::json!({"schemaVersion": 1, "skills": {}})
    } else {
        serde_json::from_str(&receipt_before).map_err(
            |_| "The project skill source record is invalid; preserve and review it before setup.",
        )?
    };
    if receipt["schemaVersion"] != 1 || !receipt["skills"].is_object() {
        return Err("The project skill source record uses an unsupported format.".into());
    }
    let catalog: Catalog = serde_json::from_str(include_str!("../resources/skills/catalog.json"))
        .map_err(|error| error.to_string())?;
    let mut candidates = BTreeMap::new();
    let versions = catalog
        .skills
        .iter()
        .map(|skill| (skill.name.clone(), skill.version.clone()))
        .collect::<BTreeMap<_, _>>();
    for skill in catalog.skills.into_iter().filter(|skill| skill.core) {
        candidates.insert(skill.name, (skill.description, true));
    }
    for skill in recommended {
        candidates
            .entry(skill.name.clone())
            .or_insert((skill.description.clone(), false));
    }
    for skill in &inventory.skills {
        let directory_name = Path::new(&skill.path)
            .parent()
            .and_then(Path::file_name)
            .and_then(|v| v.to_str())
            .unwrap_or(&skill.name);
        candidates
            .entry(directory_name.to_string())
            .or_insert((skill.description.clone(), false));
    }
    if candidates.len() > 128 {
        return Err(
            "More than 128 project skills were found. Review a smaller project directory.".into(),
        );
    }
    if let Some(selected) = selected {
        if selected.iter().any(|name| !candidates.contains_key(name)) {
            return Err("The selected skills changed. Refresh the setup review.".into());
        }
    }
    let mut skills = Vec::new();
    let mut sources = BTreeMap::new();
    for (name, (description, core)) in candidates {
        if !valid_name(&name) {
            continue;
        }
        let mut existing_paths = Vec::new();
        let mut copies = Vec::new();
        let mut issue = None;
        for prefix in SKILL_ROOTS {
            let relative = format!("{prefix}/{name}");
            match safe_path(&root, &relative) {
                Err(error) => {
                    issue = Some(error);
                    existing_paths.push(relative);
                }
                Ok(path) if path.exists() => {
                    existing_paths.push(relative.clone());
                    if let Some(files) = receipt["skills"][&name]["files"].as_array() {
                        for file in files {
                            let file = file.as_str().ok_or("Invalid skill source file record")?;
                            let required = safe_path(&root, &format!("{relative}/{file}"))?;
                            if !required.is_file() {
                                issue = Some(format!(
                                    "{relative} is missing a previously installed supporting file: {file}. Restore or review the project copy."
                                ));
                            }
                        }
                    }
                    let definition = inventory
                        .skills
                        .iter()
                        .find(|skill| skill.path == format!("{relative}/SKILL.md"));
                    if !definition.is_some_and(|skill| skill.valid && skill.scope == "project") {
                        issue = Some(format!(
                            "{relative} needs a valid project-owned SKILL.md. Existing files will be preserved."
                        ));
                        continue;
                    }
                    match skill_library::skill_bundle_fingerprint(&path) {
                        Ok((hash, _, _)) => copies.push((path, hash)),
                        Err(error) => issue = Some(format!("{relative}: {error}")),
                    }
                }
                _ => {}
            }
        }
        if copies
            .iter()
            .map(|(_, hash)| hash)
            .collect::<BTreeSet<_>>()
            .len()
            > 1
        {
            issue = Some("Different project versions exist for this skill. Review them before connecting another copy; none will be replaced.".into());
        }
        let recommendation = recommended.iter().find(|skill| skill.name == name);
        let source = copies.first().cloned().or_else(|| recommendation.and_then(|skill| {
            match skill_library::skill_bundle_fingerprint(&skill.source) {
                Ok((hash, _, _)) if hash == skill.fingerprint => Some((skill.source.clone(), hash)),
                _ => { issue = Some("The recommended source changed or is incomplete. Refresh the recommendations.".into()); None }
            }
        })).or_else(|| {
            let path = bundled_root.join(&name);
            core.then(|| {
                skill_library::skill_bundle_fingerprint(&path)
                    .ok()
                    .map(|(hash, _, _)| (path, hash))
            })
            .flatten()
        });
        let (source, fingerprint) = source.unwrap_or_else(|| {
            issue.get_or_insert("No complete skill source is available.".into());
            (PathBuf::new(), String::new())
        });
        let add_paths = [".agents/skills", ".claude/skills"]
            .into_iter()
            .map(|prefix| format!("{prefix}/{name}"))
            .filter(|path| !existing_paths.contains(path))
            .collect::<Vec<_>>();
        let state = if issue.is_some() {
            "needs-attention"
        } else if add_paths.is_empty() {
            "connected"
        } else {
            "recommended"
        };
        let chosen = issue.is_none() && selected.map_or(true, |names| names.contains(&name));
        sources.insert(name.clone(), source);
        skills.push(SetupSkill { name, description, reason: if !existing_paths.is_empty() { "Keep the project's existing skill and make it discoverable in both Codex and Claude Code." } else { "Core working practice; read its full instructions only when relevant to the task." }.into(), state: state.into(), selected: chosen, recommendation_kind: if !existing_paths.is_empty() { "existing" } else if core { "core" } else { "project" }.into(), existing_paths, add_paths, fingerprint, issue });
    }
    for skill in &mut skills {
        if skill.existing_paths.is_empty() {
            if let Some(recommendation) = recommended.iter().find(|item| item.name == skill.name) {
                skill.reason = recommendation.reason.clone();
            }
        }
    }
    let connected = skills
        .iter()
        .filter(|skill| skill.issue.is_none() && (skill.selected || skill.state == "connected"))
        .collect::<Vec<_>>();
    let mut body = String::from(
        "## Project skills\n\nThese skills are owned by this project. Read the relevant SKILL.md before applying it, and load supporting files only as needed. Preserve existing project instructions; surface material conflicts instead of silently overriding them.\n",
    );
    for skill in &connected {
        body.push_str(&format!(
            "\n- [{}](.agents/skills/{}/SKILL.md): {}",
            skill.name,
            skill.name,
            skill_rule(&skill.name)
        ));
    }
    if connected
        .iter()
        .any(|skill| skill.name == "build-deploy-install")
    {
        body.push_str("\n\nWhen using common-sense-ui, operational-integrity (formerly operation-integrity), or loopy, also read [build-deploy-install](.agents/skills/build-deploy-install/SKILL.md). This handoff applies even to older or customized copies of those skills; preserve their project-specific instructions. Build and deploy after authorized software implementation, not during read-only reviews or planning. Skill availability does not expand deployment authority.\n");
    }
    body.push_str("\n\nSkill availability does not grant permission to execute scripts, publish, or change unrelated files. No agent team is required.\n");
    let mut guidance = Vec::new();
    for skill in skills.iter().filter(|skill| skill.selected) {
        if receipt["skills"].get(&skill.name).is_none() || !skill.add_paths.is_empty() {
            let source = &sources[&skill.name];
            receipt["skills"][&skill.name] = serde_json::json!({
                "fingerprint": skill.fingerprint,
                "source": if source.starts_with(&root) { "project-owned" } else if recommended.iter().any(|item| item.name == skill.name) { "recommended local library skill" } else { "CNerd Forge bundled skill" },
                "version": if source.starts_with(&root) { "project-owned".to_string() } else { versions.get(&skill.name).cloned().unwrap_or_default() },
                "files": skill_library::skill_bundle_files(source)?,
            });
        }
    }
    if !connected.is_empty() {
        let receipt_after = format!(
            "{}\n",
            serde_json::to_string_pretty(&receipt).map_err(|error| error.to_string())?
        );
        guidance.push(GuidanceChange {
            path: ".cnerd/portable-skills.json".into(),
            before: receipt_before,
            after: receipt_after,
        });
        for (relative, content) in [("AGENTS.md", body), ("CLAUDE.md", "## Project skill guidance\n\nRead and follow the project instructions in @AGENTS.md. Project skills are available under `.claude/skills/`; load only the skills relevant to the task.\n".to_string())] {
            let before = read_guidance(&root, relative)?;
            let after = merge_guidance(&before, &content)?;
            guidance.push(GuidanceChange { path: relative.into(), before, after });
        }
    }
    let project_has_content = fs::read_dir(&root)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .any(|entry| {
            !matches!(
                entry.file_name().to_str(),
                Some(
                    ".git"
                        | ".cnerd"
                        | ".agents"
                        | ".claude"
                        | ".codex"
                        | "AGENTS.md"
                        | "CLAUDE.md"
                        | ".DS_Store"
                )
            )
        });
    let mut existing_guidance = inventory
        .guidance
        .iter()
        .map(|item| item.path.clone())
        .collect::<Vec<_>>();
    if root.join("CLAUDE.md").exists() && !existing_guidance.iter().any(|p| p == "CLAUDE.md") {
        existing_guidance.push("CLAUDE.md".into());
    }
    let mut preview = SkillSetupPreview {
        workspace_path: root.to_string_lossy().into(),
        project_kind: if project_has_content {
            "existing"
        } else {
            "new"
        }
        .into(),
        existing_guidance,
        existing_agent_count: inventory.agents.len(),
        skills,
        guidance,
        warnings: inventory.warnings,
        fingerprint: String::new(),
    };
    if inventory.truncated {
        preview.warnings.push("Project instruction discovery reached its scan limit; nested guidance may be incomplete.".into());
    }
    preview.fingerprint = digest(&serde_json::to_vec(&preview).map_err(|error| error.to_string())?);
    Ok(Plan { preview, sources })
}

/// Apply only the exact reviewed plan. Each bundle is staged and verified before it
/// becomes visible; guidance is last, so a failed install never advertises a missing bundle.
/// A retry inventories any completed copies and does not replace or duplicate them.
#[cfg(test)]
fn apply(
    workspace: &str,
    bundled_root: &Path,
    selected: &[String],
    expected: &str,
) -> Result<SkillSetupPreview, String> {
    apply_recommended(workspace, bundled_root, selected, expected, &[])
}

pub fn apply_recommended(
    workspace: &str,
    bundled_root: &Path,
    selected: &[String],
    expected: &str,
    recommended: &[RecommendedSkill],
) -> Result<SkillSetupPreview, String> {
    let plan = plan(workspace, bundled_root, Some(selected), recommended)?;
    if plan.preview.fingerprint != expected {
        return Err("Project files or skill sources changed after review. Refresh and review the updated setup.".into());
    }
    let root = Path::new(&plan.preview.workspace_path);
    for skill in plan.preview.skills.iter().filter(|skill| skill.selected) {
        for relative in &skill.add_paths {
            let target = safe_path(root, relative)?;
            if target.exists() {
                return Err(
                    "A skill destination appeared during setup. Refresh before continuing.".into(),
                );
            }
            let parent = target.parent().ok_or("Invalid skill destination")?;
            fs::create_dir_all(parent).map_err(|error| error.to_string())?;
            // Interrupted staging must never be discoverable as an installed skill.
            let staging = safe_path(
                root,
                &format!(".cnerd/skill-setup-staging/{}", Uuid::new_v4()),
            )?;
            let result = (|| {
                skill_library::copy_directory(&plan.sources[&skill.name], &staging)?;
                let (hash, _, _) = skill_library::skill_bundle_fingerprint(&staging)?;
                if hash != skill.fingerprint {
                    return Err(
                        "The skill source changed while copying. Refresh the setup review.".into(),
                    );
                }
                safe_path(root, relative)?;
                if target.exists() {
                    return Err("A skill destination appeared during setup.".into());
                }
                fs::rename(&staging, &target).map_err(|error| error.to_string())
            })();
            if staging.exists() {
                let _ = fs::remove_dir_all(&staging);
            }
            result?;
        }
    }
    for change in &plan.preview.guidance {
        if read_guidance(root, &change.path)? != change.before {
            return Err(format!(
                "{} changed during setup. Skills were copied; review guidance again.",
                change.path
            ));
        }
        if change.before == change.after {
            continue;
        }
        let target = safe_path(root, &change.path)?;
        fs::create_dir_all(target.parent().ok_or("Invalid guidance path")?)
            .map_err(|error| error.to_string())?;
        // Retain byte-for-byte recovery material inside the project, with no external dependency.
        if target.exists() {
            let backup = safe_path(
                root,
                &format!(
                    ".cnerd/skill-setup-backups/{}/{}",
                    digest(change.before.as_bytes()),
                    change.path
                ),
            )?;
            fs::create_dir_all(backup.parent().ok_or("Invalid backup path")?)
                .map_err(|error| error.to_string())?;
            if !backup.exists() {
                fs::write(&backup, &change.before).map_err(|error| error.to_string())?;
            }
            if fs::read(&backup).map_err(|error| error.to_string())? != change.before.as_bytes() {
                return Err("The instruction backup did not verify.".into());
            }
        }
        let temporary = root.join(format!(".cnerd-guidance-{}", Uuid::new_v4()));
        fs::write(&temporary, &change.after).map_err(|error| error.to_string())?;
        if target.exists() {
            fs::set_permissions(
                &temporary,
                fs::metadata(&target)
                    .map_err(|error| error.to_string())?
                    .permissions(),
            )
            .map_err(|error| error.to_string())?;
        }
        if read_guidance(root, &change.path)? != change.before {
            let _ = fs::remove_file(&temporary);
            return Err("Instructions changed before saving. Refresh the setup review.".into());
        }
        fs::rename(&temporary, &target).map_err(|error| error.to_string())?;
    }
    preview_recommended(workspace, bundled_root, Some(selected), recommended)
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let root =
                std::env::temp_dir().join(format!("cnerd-portable-skills-{}", Uuid::new_v4()));
            fs::create_dir_all(&root).unwrap();
            Self(root)
        }
        fn path(&self) -> &str {
            self.0.to_str().unwrap()
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn bundled() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("resources/skills")
    }
    fn selected(preview: &SkillSetupPreview) -> Vec<String> {
        preview
            .skills
            .iter()
            .filter(|s| s.selected)
            .map(|s| s.name.clone())
            .collect()
    }
    fn install(root: &Fixture) -> SkillSetupPreview {
        let p = preview(root.path(), &bundled(), None).unwrap();
        apply(root.path(), &bundled(), &selected(&p), &p.fingerprint).unwrap()
    }
    fn custom(root: &Fixture, prefix: &str, name: &str, text: &str) {
        let path = root.0.join(prefix).join(name);
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("SKILL.md"), format!("---\nname: {name}\ndescription: Project-specific practice.\n---\n# Practice\n{text}\n")).unwrap();
        fs::create_dir_all(path.join("references")).unwrap();
        fs::write(
            path.join("references/detail.md"),
            "Required project evidence",
        )
        .unwrap();
    }
    #[test]
    fn delivery_handoff_preserves_custom_parent_skills() {
        let root = Fixture::new();
        custom(
            &root,
            ".agents/skills",
            "common-sense-ui",
            "Keep my exact custom UI rules.",
        );
        let parent = root.0.join(".agents/skills/common-sense-ui/SKILL.md");
        let before = fs::read(&parent).unwrap();
        install(&root);
        assert_eq!(fs::read(&parent).unwrap(), before);
        assert!(
            root.0
                .join(".agents/skills/build-deploy-install/SKILL.md")
                .is_file()
        );
        assert!(
            root.0
                .join(".claude/skills/build-deploy-install/SKILL.md")
                .is_file()
        );
        let guidance = fs::read_to_string(root.0.join("AGENTS.md")).unwrap();
        assert!(guidance.contains("This handoff applies even to older or customized copies"));
        let again = preview(root.path(), &bundled(), None).unwrap();
        assert!(
            again
                .guidance
                .iter()
                .all(|change| change.before == change.after)
        );
    }

    #[test]
    fn preview_is_read_only_and_installs_complete_bundles_for_both_tools() {
        let root = Fixture::new();
        let p = preview(root.path(), &bundled(), None).unwrap();
        assert_eq!(p.project_kind, "new");
        assert_eq!(p.skills.len(), 6);
        assert_eq!(fs::read_dir(&root.0).unwrap().count(), 0);
        let result = apply(root.path(), &bundled(), &selected(&p), &p.fingerprint).unwrap();
        for skill in result.skills {
            assert_eq!(skill.state, "connected");
            for prefix in [".agents/skills", ".claude/skills"] {
                assert_eq!(
                    skill_library::skill_bundle_fingerprint(&root.0.join(prefix).join(&skill.name))
                        .unwrap()
                        .0,
                    skill_library::skill_bundle_fingerprint(&bundled().join(&skill.name))
                        .unwrap()
                        .0
                );
            }
        }
        assert!(!root.0.join(".codex/agents").exists());
        assert!(!root.0.join(".claude/agents").exists());
    }
    #[test]
    fn keeps_custom_skill_support_files_instead_of_replacing_with_core() {
        let root = Fixture::new();
        custom(
            &root,
            ".agents/skills",
            "minimal-change",
            "Owner instructions.",
        );
        let hash =
            skill_library::skill_bundle_fingerprint(&root.0.join(".agents/skills/minimal-change"))
                .unwrap()
                .0;
        install(&root);
        assert_eq!(
            skill_library::skill_bundle_fingerprint(&root.0.join(".claude/skills/minimal-change"))
                .unwrap()
                .0,
            hash
        );
    }
    #[test]
    fn preserves_owner_guidance_and_agents_and_is_idempotent() {
        let root = Fixture::new();
        let owner = "# Owner rules\r\nKeep these exact bytes.\r\n";
        fs::write(root.0.join("AGENTS.md"), owner).unwrap();
        fs::write(root.0.join("CLAUDE.md"), "Claude owner rules").unwrap();
        fs::create_dir_all(root.0.join(".codex/agents")).unwrap();
        fs::write(root.0.join(".codex/agents/owner.toml"), "owner file").unwrap();
        install(&root);
        let first = fs::read_to_string(root.0.join("AGENTS.md")).unwrap();
        assert!(first.starts_with(owner));
        let p = install(&root);
        assert!(p.guidance.iter().all(|g| g.before == g.after));
        assert_eq!(fs::read_to_string(root.0.join("AGENTS.md")).unwrap(), first);
        assert_eq!(
            fs::read_to_string(root.0.join(".codex/agents/owner.toml")).unwrap(),
            "owner file"
        );
        assert_eq!(first.matches(START).count(), 1);
    }
    #[test]
    fn conflicts_remain_unselected_and_untouched() {
        let root = Fixture::new();
        custom(&root, ".agents/skills", "minimal-change", "First version");
        custom(&root, ".claude/skills", "minimal-change", "Second version");
        let p = install(&root);
        let skill = p
            .skills
            .iter()
            .find(|s| s.name == "minimal-change")
            .unwrap();
        assert_eq!(skill.state, "needs-attention");
        assert!(!skill.selected);
        assert!(
            fs::read_to_string(root.0.join(".claude/skills/minimal-change/SKILL.md"))
                .unwrap()
                .contains("Second version")
        );
        assert!(
            !fs::read_to_string(root.0.join("AGENTS.md"))
                .unwrap()
                .contains("[minimal-change]")
        );
    }
    #[test]
    fn selection_and_stale_review_are_enforced_before_writes() {
        let root = Fixture::new();
        let names = vec!["context-efficiency".to_string()];
        let p = preview(root.path(), &bundled(), Some(&names)).unwrap();
        fs::write(root.0.join("AGENTS.md"), "Changed after review").unwrap();
        assert!(
            apply(root.path(), &bundled(), &names, &p.fingerprint)
                .unwrap_err()
                .contains("changed after review")
        );
        assert!(!root.0.join(".agents").exists());
        let p = preview(root.path(), &bundled(), Some(&names)).unwrap();
        apply(root.path(), &bundled(), &names, &p.fingerprint).unwrap();
        assert!(!root.0.join(".agents/skills/minimal-change").exists());
        assert!(
            root.0
                .join(".agents/skills/context-efficiency/SKILL.md")
                .exists()
        );
    }
    #[test]
    fn resumes_partial_install_and_detects_deleted_support_files() {
        let root = Fixture::new();
        skill_library::copy_directory(
            &bundled().join("common-sense-ui"),
            &root.0.join(".agents/skills/common-sense-ui"),
        )
        .unwrap();
        let p = install(&root);
        assert!(p.skills.iter().all(|s| s.state == "connected"));
        fs::remove_file(root.0.join(".claude/skills/common-sense-ui/SKILL.md")).unwrap();
        let p = preview(root.path(), &bundled(), None).unwrap();
        assert_eq!(
            p.skills
                .iter()
                .find(|s| s.name == "common-sense-ui")
                .unwrap()
                .state,
            "needs-attention"
        );
    }
    #[test]
    fn copied_project_keeps_all_instruction_links_and_bundles_local() {
        let root = Fixture::new();
        install(&root);
        let relocated = Fixture::new();
        skill_library::copy_directory(&root.0, &relocated.0).unwrap();
        drop(root);
        let p = preview(relocated.path(), &bundled(), None).unwrap();
        assert!(p.skills.iter().all(|s| s.state == "connected"));
        assert!(p.guidance.iter().all(|g| g.before == g.after));
        assert!(
            !fs::read_to_string(relocated.0.join("AGENTS.md"))
                .unwrap()
                .contains(env!("CARGO_MANIFEST_DIR"))
        );
    }
    #[test]
    fn deleted_support_files_in_both_copies_fail_inventory_verification() {
        let root = Fixture::new();
        custom(
            &root,
            ".agents/skills",
            "project-review",
            "Read references/detail.md",
        );
        install(&root);
        for prefix in [".agents/skills", ".claude/skills"] {
            fs::remove_file(
                root.0
                    .join(prefix)
                    .join("project-review/references/detail.md"),
            )
            .unwrap();
        }
        let inventory = project_setup::inspect("test", root.path(), None).unwrap();
        assert!(
            inventory
                .skills
                .iter()
                .filter(|s| s.name == "project-review")
                .all(|s| !s.valid)
        );
        let p = preview(root.path(), &bundled(), None).unwrap();
        assert_eq!(
            p.skills
                .iter()
                .find(|s| s.name == "project-review")
                .unwrap()
                .state,
            "needs-attention"
        );
    }

    #[test]
    fn recommended_library_skill_is_copied_with_evidence_and_freshness_check() {
        let library = Fixture::new();
        let root = Fixture::new();
        custom(
            &library,
            "skills",
            "react-review",
            "Read references/detail.md",
        );
        let source = library.0.join("skills/react-review");
        let recommendations = vec![RecommendedSkill {
            name: "react-review".into(),
            description: "Review React components".into(),
            reason: "React dependency found in package.json".into(),
            fingerprint: skill_library::skill_bundle_fingerprint(&source).unwrap().0,
            source,
        }];
        let p = preview_recommended(root.path(), &bundled(), None, &recommendations).unwrap();
        assert!(p.skills.iter().any(|s| s.reason.contains("package.json")));
        apply_recommended(
            root.path(),
            &bundled(),
            &selected(&p),
            &p.fingerprint,
            &recommendations,
        )
        .unwrap();
        assert!(
            root.0
                .join(".claude/skills/react-review/references/detail.md")
                .is_file()
        );
    }

    #[test]
    #[ignore = "Creates a retained fixture for external CLI and visual verification"]
    fn export_portability_fixture() {
        let output = PathBuf::from(
            std::env::var("CNERD_PORTABILITY_FIXTURE").expect("Set an empty fixture directory"),
        );
        assert!(!output.exists(), "Use a fresh fixture path");
        fs::create_dir_all(&output).unwrap();
        let original = Fixture::new();
        custom(
            &original,
            ".agents/skills",
            "project-proof",
            "For a portability check, read references/detail.md and report the proof phrase from that file. Do not edit files.",
        );
        fs::write(original.0.join(".agents/skills/project-proof/references/detail.md"), "Project-owned portability proof: amber otter 7319. This supporting file travels with the project.").unwrap();
        fs::write(original.0.join("AGENTS.md"), "# Fixture owner instructions\nFor portability checks, use project-proof and the relevant core skills from this project. Keep the check read-only.\n").unwrap();
        let before = preview(original.path(), &bundled(), None).unwrap();
        fs::write(
            output.join("attachment-preview.json"),
            serde_json::to_string_pretty(&before).unwrap(),
        )
        .unwrap();
        install(&original);
        let relocated = output.join("relocated");
        skill_library::copy_directory(&original.0, &relocated).unwrap();
        drop(original);
        let verified = preview(relocated.to_str().unwrap(), &bundled(), None).unwrap();
        assert!(verified.skills.iter().all(|s| s.state == "connected"));
        fs::write(
            output.join("relocated-preview.json"),
            serde_json::to_string_pretty(&verified).unwrap(),
        )
        .unwrap();
        println!("PORTABILITY_FIXTURE={}", relocated.display());
    }

    #[test]
    fn malformed_managed_markers_do_not_overwrite_instructions() {
        let root = Fixture::new();
        fs::write(root.0.join("AGENTS.md"), START).unwrap();
        assert!(preview(root.path(), &bundled(), None).is_err());
        assert_eq!(fs::read_to_string(root.0.join("AGENTS.md")).unwrap(), START);
    }
    #[cfg(unix)]
    #[test]
    fn rejects_linked_ancestors_and_linked_support_files() {
        use std::os::unix::fs::symlink;
        let root = Fixture::new();
        let outside = Fixture::new();
        symlink(&outside.0, root.0.join(".agents")).unwrap();
        assert!(preview(root.path(), &bundled(), None).is_err());
        fs::remove_file(root.0.join(".agents")).unwrap();
        custom(
            &root,
            ".agents/skills",
            "custom",
            "Read references/detail.md",
        );
        symlink(
            &outside.0,
            root.0.join(".agents/skills/custom/references/external"),
        )
        .unwrap();
        let p = preview(root.path(), &bundled(), None).unwrap();
        assert_eq!(
            p.skills.iter().find(|s| s.name == "custom").unwrap().state,
            "needs-attention"
        );
        assert_eq!(fs::read_dir(&outside.0).unwrap().count(), 0);
    }
}
