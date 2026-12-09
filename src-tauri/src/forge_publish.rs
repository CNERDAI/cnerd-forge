use std::{
    collections::BTreeSet,
    fs::{self, File, OpenOptions},
    io::{ErrorKind, Write},
    path::{Component, Path, PathBuf},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, State};
use uuid::Uuid;

use crate::{
    AppState, agent_library, agent_profiles,
    core::{AgentProfile, ProjectSetupInventory},
    master_library, project_setup, skill_library,
};

#[cfg(target_os = "macos")]
#[path = "forge_publish_fs.rs"]
mod secure_fs;

#[path = "forge_updater.rs"]
pub(crate) mod updater;

const LOCK: &str = ".cnerd/sources.lock.json";
const MAX_FILE: u64 = 16 * 1024 * 1024;
const MAX_PUBLISH_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct BundleFile {
    path: String,
    contents: Vec<u8>,
    mode: u32,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) enum Content {
    File(Vec<u8>),
    Bundle(Vec<BundleFile>),
}

impl Content {
    fn fingerprint(&self) -> String {
        match self {
            Self::File(bytes) => hash(bytes),
            Self::Bundle(files) => skill_library::fingerprint_directory_bundle(
                &mut files
                    .iter()
                    .map(|f| (f.path.clone(), f.contents.clone()))
                    .collect::<Vec<_>>(),
            ),
        }
    }

    pub(crate) fn same(&self, other: &Self) -> bool {
        // The portable fingerprint describes bytes. The transaction also
        // compares executable bits so changes to scripts are preserved.
        match (self, other) {
            (Self::File(a), Self::File(b)) => a == b,
            (Self::Bundle(a), Self::Bundle(b)) => {
                a.len() == b.len()
                    && a.iter().zip(b).all(|(a, b)| {
                        a.path == b.path && a.contents == b.contents && a.mode == b.mode
                    })
            }
            _ => false,
        }
    }

    fn complete_digest(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.fingerprint().as_bytes());
        if let Self::Bundle(files) = self {
            for file in files {
                hasher.update(file.mode.to_le_bytes());
            }
        }
        format!("{:x}", hasher.finalize())
    }

    fn size(&self) -> usize {
        match self {
            Self::File(bytes) => bytes.len(),
            Self::Bundle(files) => files.iter().map(|file| file.contents.len()).sum(),
        }
    }

    fn description(&self) -> Option<String> {
        match self {
            Self::File(bytes) => preview_text(bytes),
            Self::Bundle(files) => files
                .iter()
                .find(|file| file.path == "SKILL.md")
                .and_then(|file| preview_text(&file.contents)),
        }
    }
}

fn preview_text(bytes: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(bytes).ok()?;
    Some(text.chars().take(64 * 1024).collect())
}

#[derive(Debug, Serialize)]
pub(crate) struct Inventory {
    inventory: ProjectSetupInventory,
    published: Vec<Published>,
    recovery_needed: bool,
}

#[derive(Debug, Serialize)]
struct Published {
    kind: String,
    id: String,
    path: String,
    status: String,
}

#[derive(Debug, Serialize)]
pub(crate) struct Preview {
    pub(crate) token: String,
    entries: Vec<PreviewEntry>,
}

#[derive(Debug, Serialize)]
struct PreviewEntry {
    path: String,
    status: String,
    before: Option<String>,
    after: Option<String>,
    files: Vec<String>,
    changes: Vec<FileChange>,
}

#[derive(Debug, Serialize)]
struct FileChange {
    path: String,
    status: &'static str,
}

struct Source {
    kind: &'static str,
    id: String,
    path: String,
    revision: String,
    content: Content,
    record_agent_attachment: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct WriteEntry {
    path: String,
    before: Option<Content>,
    after: Content,
    profile_id: Option<String>,
    #[serde(default)]
    prior_attachment: Option<(String, Option<String>, Option<String>)>,
}

#[derive(Debug, Deserialize, Serialize)]
struct Journal {
    id: Uuid,
    root: PathBuf,
    entries: Vec<WriteEntry>,
}

struct PublishPlan {
    preview: Preview,
    writes: Vec<WriteEntry>,
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn fail(context: &str, error: std::io::Error) -> String {
    format!("{context}: {error}")
}

fn app_data(app: &AppHandle) -> Result<PathBuf, String> {
    crate::native_paths::app_data_dir(app).map_err(|e| e.to_string())
}

fn project_root(path: &str) -> Result<PathBuf, String> {
    let root = fs::canonicalize(path).map_err(|e| fail("Could not open the project folder", e))?;
    if !root.is_dir() {
        return Err("The selected project must be a folder.".into());
    }
    Ok(root)
}

fn path_in(root: &Path, relative: &str, create_parents: bool) -> Result<PathBuf, String> {
    let components = Path::new(relative).components().collect::<Vec<_>>();
    if components.is_empty()
        || components
            .iter()
            .any(|part| !matches!(part, Component::Normal(_)))
    {
        return Err("Invalid relative project path.".into());
    }
    let mut path = root.to_path_buf();
    for component in &components[..components.len() - 1] {
        path.push(component.as_os_str());
        match fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() && !meta.file_type().is_symlink() => {}
            Ok(_) => return Err(format!("Use an ordinary directory at {}.", path.display())),
            Err(e) if e.kind() == ErrorKind::NotFound && create_parents => {
                fs::create_dir(&path)
                    .map_err(|e| fail("Could not create the project folder", e))?;
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => return Err(fail("Could not inspect the project folder", e)),
        }
    }
    path.push(components.last().expect("nonempty").as_os_str());
    Ok(path)
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options
        .open(path)
        .map_err(|e| fail("Could not open the definition", e))?;
    let meta = file.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > MAX_FILE {
        return Err("The definition must be a regular file within the size limit.".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_FILE {
        return Err("The definition exceeds the size limit.".into());
    }
    Ok(bytes)
}

pub(crate) fn bundle(path: &Path) -> Result<Content, String> {
    let (fingerprint, _, bytes) = skill_library::skill_bundle_fingerprint(path)?;
    if bytes as usize > MAX_PUBLISH_BYTES {
        return Err("This skill exceeds the publish size limit.".into());
    }
    ensure_ordinary_bundle(path)?;
    let mut files = Vec::new();
    for relative in skill_library::skill_bundle_files(path)? {
        let source = path_in(path, &relative, false)?;
        let meta = fs::symlink_metadata(&source).map_err(|e| e.to_string())?;
        if !meta.is_file() || meta.file_type().is_symlink() {
            return Err("Skill bundles must contain ordinary files.".into());
        }
        #[cfg(unix)]
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            meta.permissions().mode() & 0o777
        };
        #[cfg(not(unix))]
        let mode = 0o600;
        files.push(BundleFile {
            path: relative,
            contents: read_file(&source)?,
            mode,
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    let content = Content::Bundle(files);
    if content.fingerprint() != fingerprint || content.size() > MAX_PUBLISH_BYTES {
        return Err("A skill changed during the scan. Try again.".into());
    }
    Ok(content)
}

fn ensure_ordinary_bundle(path: &Path) -> Result<(), String> {
    let mut dirs = vec![(path.to_path_buf(), 0)];
    let mut visited = 0;
    while let Some((dir, depth)) = dirs.pop() {
        let entries = fs::read_dir(&dir).map_err(|e| e.to_string())?;
        let mut count = 0;
        for entry in entries {
            count += 1;
            visited += 1;
            if visited > 1500 || depth > 20 {
                return Err("This skill exceeds the publish folder limits.".into());
            }
            let entry = entry.map_err(|e| e.to_string())?;
            let kind = entry.file_type().map_err(|e| e.to_string())?;
            if kind.is_dir() {
                dirs.push((entry.path(), depth + 1));
            } else if !kind.is_file() {
                return Err(
                    "A skill contains a link or unsupported file. Review it before publishing."
                        .into(),
                );
            }
        }
        if count == 0 {
            return Err(
                "A skill contains an empty folder. Review its contents before publishing.".into(),
            );
        }
    }
    Ok(())
}

fn existing(root: &Path, relative: &str, is_bundle: bool) -> Result<Option<Content>, String> {
    let path = path_in(root, relative, false)?;
    match fs::symlink_metadata(&path) {
        Ok(meta) if !meta.file_type().is_symlink() && is_bundle && meta.is_dir() => {
            bundle(&path).map(Some)
        }
        Ok(meta) if !meta.file_type().is_symlink() && !is_bundle && meta.is_file() => {
            read_file(&path).map(Content::File).map(Some)
        }
        Ok(_) => Err(format!("Review the link or unexpected file at {relative}.")),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(fail("Could not inspect the project file", e)),
    }
}

fn agent_source(profile: &AgentProfile, data: &Path) -> Result<Source, String> {
    let id = &profile.id;
    let (name, contents) = match agent_library::preserved_agent_source(data, id)? {
        Some(saved) if saved.provider == "codex" => (saved.file_name, read_file(&saved.path)?),
        Some(_) => return Err(
            "This master uses a different host format. Keep its original or create a Codex agent."
                .into(),
        ),
        None => {
            let name = if profile.kind == "builtin" {
                format!("cnerd-{}.toml", profile.role)
            } else {
                agent_library::managed_file_name(id)
            };
            (
                name,
                agent_library::render_codex_project_agent(profile)?.into_bytes(),
            )
        }
    };
    Ok(Source {
        kind: "agent",
        id: id.clone(),
        path: format!(".codex/agents/{name}"),
        revision: profile.revision.to_string(),
        content: Content::File(contents),
        record_agent_attachment: profile.kind == "custom",
    })
}

fn skill_source(
    app: &AppHandle,
    state: &AppState,
    data: &Path,
    id: &str,
) -> Result<Source, String> {
    let mut root = match master_library::master_skill_path(&state.db, data, id) {
        Ok(path) => path,
        Err(original) => {
            let catalog = crate::bundled_skills::skill_catalog(app)?;
            let item = catalog
                .into_iter()
                .find(|item| item.id == id)
                .ok_or(original)?;
            PathBuf::from(item.source_path)
        }
    };
    if root.file_name().is_some_and(|name| name == "SKILL.md") {
        root.pop();
    }
    let name = root
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("The skill is missing a valid folder name.")?;
    let content = bundle(&root)?;
    let text = content
        .description()
        .ok_or("This skill needs a readable SKILL.md.")?;
    skill_library::validate_new_skill_proposal(name, &text)?;
    Ok(Source {
        kind: "skill",
        id: id.to_string(),
        path: format!(".agents/skills/{name}"),
        revision: content.fingerprint(),
        content,
        record_agent_attachment: false,
    })
}

fn sources(
    app: &AppHandle,
    state: &AppState,
    data: &Path,
    kind: &str,
    id: &str,
) -> Result<Vec<Source>, String> {
    match kind {
        "agent" => Ok(vec![agent_source(&state.db.get_agent_profile(id)?, data)?]),
        "skill" => Ok(vec![skill_source(app, state, data, id)?]),
        "team" => {
            let team = state.db.get_agent_group(id)?;
            if !team.valid || team.state == "archived" {
                return Err(
                    "Check the team's lead and available members before publishing.".into(),
                );
            }
            let mut selected = Vec::new();
            let mut payload_size = 0usize;
            for member in team.agents {
                let profile = if member.source_kind == "builtin-role" {
                    agent_profiles::instantiate_default("", &member.source_id)
                        .ok_or("A built-in team member is unavailable.")?
                } else {
                    state.db.get_agent_profile(&member.source_id)?
                };
                let source = agent_source(&profile, data)?;
                payload_size = add_source_size(payload_size, &source)?;
                selected.push(source);
            }
            for skill in team.skills {
                let source = skill_source(app, state, data, &skill.skill_id)?;
                payload_size = add_source_size(payload_size, &source)?;
                selected.push(source);
            }
            Ok(selected)
        }
        _ => Err("Choose an agent, skill or team.".into()),
    }
}

fn add_source_size(total: usize, source: &Source) -> Result<usize, String> {
    let total = total.saturating_add(source.content.size());
    if total > MAX_PUBLISH_BYTES {
        return Err("Publish these definitions in smaller groups.".into());
    }
    Ok(total)
}

fn read_lock(root: &Path) -> Result<(Option<Content>, Value), String> {
    let before = existing(root, LOCK, false)?;
    let manifest = match &before {
        Some(Content::File(bytes)) => serde_json::from_slice::<Value>(bytes)
            .map_err(|e| format!("Review the existing Forge source record: {e}"))?,
        None => json!({"schemaVersion": 1, "entries": []}),
        _ => unreachable!(),
    };
    if manifest["schemaVersion"] != 1 || !manifest["entries"].is_array() {
        return Err("This project uses a different Forge source record format.".into());
    }
    Ok((before, manifest))
}

fn status(actual: Option<&str>, previous: Option<&str>, proposed: &str) -> &'static str {
    match (actual, previous) {
        (None, None) => "new",
        (None, Some(_)) => "missing",
        (Some(actual), Some(_)) if actual == proposed => "current",
        (Some(actual), Some(previous)) if actual == previous => "update",
        (Some(_), Some(previous)) if previous == proposed => "edited",
        (Some(_), Some(_)) => "conflict",
        (Some(_), None) => "needs-review",
    }
}

fn source_status(
    actual: Option<&Content>,
    previous: Option<&str>,
    complete_previous: Option<&str>,
    proposed: &Content,
) -> &'static str {
    match proposed {
        Content::File(_) => status(
            actual.map(Content::fingerprint).as_deref(),
            previous,
            &proposed.fingerprint(),
        ),
        Content::Bundle(_) => {
            if actual.is_some() && previous.is_some() && complete_previous.is_none() {
                return "needs-review";
            }
            status(
                actual.map(Content::complete_digest).as_deref(),
                complete_previous.or(previous),
                &proposed.complete_digest(),
            )
        }
    }
}

fn build_plan(
    root: &Path,
    state: &AppState,
    project_id: &str,
    selected: &[Source],
) -> Result<PublishPlan, String> {
    let (lock_before, mut manifest) = read_lock(root)?;
    let records = manifest["entries"]
        .as_array_mut()
        .expect("validated entries");
    let mut names = BTreeSet::new();
    let mut entries = Vec::new();
    let mut writes = Vec::new();
    let mut reviewed = Vec::new();
    let mut plan_bytes = 0usize;
    for source in selected {
        if !names.insert(source.path.to_lowercase()) {
            return Err(format!("More than one definition uses {}.", source.path));
        }
        let entry = records
            .iter()
            .find(|item| item["destination"] == source.path);
        let owner = format!("{}:{}", source.kind, source.id);
        let expected = entry
            .filter(|item| item["sourceType"] == "forge-master" && item["sourcePath"] == owner)
            .and_then(|item| item["fingerprint"].as_str())
            .map(str::to_string);
        let prior_attachment = if source.record_agent_attachment {
            state.db.agent_profile_attachment(project_id, &source.id)?
        } else {
            None
        };
        let expected = if entry.is_none() {
            prior_attachment
                .as_ref()
                .filter(|(mode, path, _)| mode == "copy" && path.as_deref() == Some(&source.path))
                .and_then(|(_, _, fingerprint)| fingerprint.clone())
        } else {
            expected
        };
        let is_bundle = matches!(source.content, Content::Bundle(_));
        let before_result = existing(root, &source.path, is_bundle);
        let after_hash = source.content.fingerprint();
        let (before, issue) = match before_result {
            Ok(before) => (before, None),
            Err(error) => (None, Some(error)),
        };
        plan_bytes = plan_bytes
            .saturating_add(source.content.size() + before.as_ref().map_or(0, Content::size));
        if plan_bytes > MAX_PUBLISH_BYTES {
            return Err("Publish these definitions in smaller groups.".into());
        }
        let complete_before = before.as_ref().map(Content::complete_digest);
        let complete_after = source.content.complete_digest();
        let complete_previous = entry.and_then(|record| record["completeFingerprint"].as_str());
        let mut disposition = source_status(
            before.as_ref(),
            expected.as_deref(),
            complete_previous,
            &source.content,
        );
        if issue.is_some() || (entry.is_some() && expected.is_none()) {
            disposition = "needs-review";
        }
        let files = match &source.content {
            Content::File(_) => vec![source.path.clone()],
            Content::Bundle(files) => files.iter().map(|file| file.path.clone()).collect(),
        };
        entries.push(PreviewEntry {
            path: source.path.clone(),
            status: disposition.into(),
            before: issue.or_else(|| before.as_ref().and_then(Content::description)),
            after: source.content.description(),
            files,
            changes: file_changes(before.as_ref(), &source.content),
        });
        reviewed.push(json!([
            source.kind,
            source.id,
            source.path,
            source.revision,
            expected,
            complete_before,
            complete_after,
            disposition
        ]));
        if matches!(disposition, "new" | "missing" | "update") {
            records.retain(|item| item["destination"] != source.path);
            records.push(json!({
                "definitionKind": source.kind, "provider": "codex", "destination": source.path,
                "sourceType": "forge-master", "sourceUrl": "", "sourcePath": owner,
                "version": source.revision, "fingerprint": after_hash, "completeFingerprint": complete_after, "license": "", "resolvedCommit": null
            }));
            writes.push(WriteEntry {
                path: source.path.clone(),
                before,
                after: source.content.clone(),
                profile_id: source.record_agent_attachment.then(|| source.id.clone()),
                prior_attachment,
            });
        }
    }
    if !writes.is_empty() {
        records.sort_by(|a, b| a["destination"].as_str().cmp(&b["destination"].as_str()));
        let mut encoded = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
        encoded.push(b'\n');
        writes.push(WriteEntry {
            path: LOCK.into(),
            before: lock_before.clone(),
            after: Content::File(encoded),
            profile_id: None,
            prior_attachment: None,
        });
    }
    let token = hash(
        &serde_json::to_vec(&json!([
            project_id,
            root,
            lock_before.as_ref().map(Content::fingerprint),
            reviewed
        ]))
        .map_err(|e| e.to_string())?,
    );
    Ok(PublishPlan {
        preview: Preview { token, entries },
        writes,
    })
}

fn file_changes(before: Option<&Content>, after: &Content) -> Vec<FileChange> {
    let Content::Bundle(after) = after else {
        return Vec::new();
    };
    let before = match before {
        Some(Content::Bundle(files)) => files.as_slice(),
        _ => &[],
    };
    let mut changes = Vec::new();
    for file in after {
        let status = match before.iter().find(|old| old.path == file.path) {
            None => "added",
            Some(old) if old.contents != file.contents || old.mode != file.mode => "changed",
            Some(_) => continue,
        };
        changes.push(FileChange {
            path: file.path.clone(),
            status,
        });
    }
    for file in before
        .iter()
        .filter(|old| !after.iter().any(|new| new.path == old.path))
    {
        changes.push(FileChange {
            path: file.path.clone(),
            status: "removed",
        });
    }
    changes
}

fn write_file(path: &Path, contents: &[u8], mode: u32) -> Result<(), String> {
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode);
    }
    #[cfg(not(unix))]
    let _ = mode;
    let mut file = options
        .open(path)
        .map_err(|e| fail("Could not prepare file", e))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(mode))
            .map_err(|e| e.to_string())?;
    }
    file.write_all(contents)
        .and_then(|_| file.sync_all())
        .map_err(|e| fail("Could not save file", e))
}

fn sync_parent(path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    File::open(path)
        .and_then(|file| file.sync_all())
        .map_err(|e| fail("Could not synchronize the project folder", e))?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

#[cfg(target_os = "macos")]
fn stage(
    parent: &secure_fs::Directory,
    name: &std::ffi::OsStr,
    content: &Content,
) -> Result<(), String> {
    match content {
        Content::File(bytes) => parent
            .write(name, bytes, 0o600)
            .map_err(|e| fail("Could not stage the definition", e)),
        Content::Bundle(files) => {
            let bundle = parent
                .make_dir(name)
                .map_err(|e| fail("Could not stage the skill folder", e))?;
            for file in files {
                let path = Path::new(&file.path);
                let parent = bundle
                    .descend(path.parent().ok_or("Invalid skill path.")?, true)
                    .map_err(|e| e.to_string())?;
                parent
                    .write(
                        path.file_name().ok_or("Invalid skill filename.")?,
                        &file.contents,
                        file.mode,
                    )
                    .and_then(|_| parent.sync())
                    .map_err(|e| fail("Could not stage a skill file", e))?;
            }
            bundle.sync().map_err(|e| e.to_string())
        }
    }
}

#[cfg(target_os = "macos")]
fn rename_checked(from: &Path, to: &Path, replace: bool) -> Result<(), String> {
    use std::{ffi::CString, os::unix::ffi::OsStrExt};
    let from = CString::new(from.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let to = CString::new(to.as_os_str().as_bytes()).map_err(|e| e.to_string())?;
    let flag = if replace {
        libc::RENAME_SWAP
    } else {
        libc::RENAME_EXCL
    };
    let result = unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), flag) };
    if result == 0 {
        Ok(())
    } else {
        Err(fail(
            "Project changed or could not be updated",
            std::io::Error::last_os_error(),
        ))
    }
}

#[cfg(not(target_os = "macos"))]
fn rename_checked(_: &Path, _: &Path, _: bool) -> Result<(), String> {
    Err("Safe Forge publishing is currently qualified on macOS.".into())
}

#[derive(Deserialize, Serialize, PartialEq, Eq)]
struct StageIdentity {
    device: u64,
    inode: u64,
    created: Option<std::time::SystemTime>,
}

#[cfg(target_os = "macos")]
fn stage_identity(path: &Path) -> Result<StageIdentity, String> {
    use std::os::unix::fs::MetadataExt;
    let meta =
        fs::symlink_metadata(path).map_err(|e| fail("Could not identify the staged write", e))?;
    if meta.file_type().is_symlink() {
        return Err("A staged write was replaced by a link.".into());
    }
    Ok(StageIdentity {
        device: meta.dev(),
        inode: meta.ino(),
        created: meta.created().ok(),
    })
}

#[cfg(target_os = "macos")]
fn progress_path(directory: &Path, journal: Uuid, index: usize) -> PathBuf {
    directory.join(format!("stage-{journal}-{index}.json"))
}

#[cfg(target_os = "macos")]
fn prepare_progress(
    directory: &Path,
    journal: Uuid,
    index: usize,
    stage: &Path,
) -> Result<(), String> {
    let path = progress_path(directory, journal, index);
    let identity = stage_identity(stage)?;
    let temp = path.with_extension(format!("{}.tmp", Uuid::new_v4()));
    write_file(
        &temp,
        &serde_json::to_vec(&identity).map_err(|e| e.to_string())?,
        0o600,
    )?;
    fs::rename(&temp, &path).map_err(|e| fail("Could not record the staged write", e))?;
    sync_parent(directory)
}

#[cfg(target_os = "macos")]
fn owned_identity(
    directory: &Path,
    journal: Uuid,
    index: usize,
    target: &Path,
) -> Result<Option<StageIdentity>, String> {
    let contents = match fs::read(progress_path(directory, journal, index)) {
        Ok(contents) => contents,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(fail("Could not read publication progress", e)),
    };
    let expected: StageIdentity = serde_json::from_slice(&contents).map_err(|e| e.to_string())?;
    Ok(stage_identity(target)
        .is_ok_and(|identity| identity == expected)
        .then_some(expected))
}

#[cfg(target_os = "macos")]
fn run_journal(
    root: &Path,
    journal: &Journal,
    progress: Option<&Path>,
    guard: Option<&StageIdentity>,
    mut record: impl FnMut(&WriteEntry) -> Result<(), String>,
) -> Result<(), String> {
    if root != journal.root {
        return Err("The original project folder is required for recovery.".into());
    }
    for (index, entry) in journal.entries.iter().enumerate() {
        let is_bundle = matches!(entry.after, Content::Bundle(_));
        let relative = Path::new(&entry.path);
        let parent = relative.parent().ok_or("Invalid project destination.")?;
        let temp_relative = parent.join(format!(".forge-stage-{}-{index}", journal.id));
        let temp_relative = temp_relative.to_str().ok_or("Unrecognized project path.")?;
        let directory = secure_fs::Directory::open(root)
            .and_then(|root| root.descend(parent, true))
            .map_err(|e| fail("Could not open an ordinary project directory", e))?;
        let target = path_in(root, &entry.path, false)?;
        let temp = path_in(root, temp_relative, false)?;
        let target_name = target.file_name().ok_or("Invalid target name.")?;
        let temp_name = temp.file_name().ok_or("Invalid stage name.")?;
        let directory_path = target.parent().ok_or("Invalid target directory.")?;
        let check_parent = || match directory.matches_path(directory_path) {
            Ok(true) => Ok(()),
            _ => Err("The project folder changed during publication.".to_string()),
        };
        check_parent()?;
        let actual = existing(root, &entry.path, is_bundle)?;
        let competing_temp = existing(root, temp_relative, is_bundle);
        let already_applied = actual.as_ref().is_some_and(|v| v.same(&entry.after));
        if already_applied
            && let Some(progress) = progress
            && owned_identity(progress, journal.id, index, &target)?.is_none()
        {
            return Err(format!(
                "{} matches the proposed version but was created outside this publish. Cancel to keep it.",
                entry.path
            ));
        }
        if !already_applied {
            let safe_to_apply = match (&actual, &entry.before) {
                (None, None) => true,
                (Some(actual), Some(before)) => actual.same(before),
                _ => false,
            };
            if !safe_to_apply {
                return Err(format!(
                    "{} changed after review. The journal retains the reviewed versions.",
                    entry.path
                ));
            }
            if !competing_temp
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .is_some_and(|staged| staged.same(&entry.after))
            {
                if fs::symlink_metadata(&temp).is_ok() {
                    let retained = format!(".forge-recovery-{}", Uuid::new_v4());
                    directory
                        .rename(temp_name, retained.as_ref(), false)
                        .map_err(|e| fail("Could not preserve the incomplete stage", e))?;
                }
                stage(&directory, temp_name, &entry.after)?;
            }
            check_parent()?;
            if let Some(progress) = progress {
                prepare_progress(progress, journal.id, index, &temp)?;
            }
            let installed = stage_identity(&temp)?;
            directory
                .rename(temp_name, target_name, entry.before.is_some())
                .map_err(|e| fail("Could not install reviewed content", e))?;
            if let Some(before) = &entry.before {
                let displaced = existing(root, temp_relative, is_bundle)?
                    .ok_or("The displaced version is missing.")?;
                let guard_matches = guard.is_none_or(|owned| {
                    stage_identity(&temp).is_ok_and(|identity| &identity == owned)
                });
                if !displaced.same(before) || !guard_matches {
                    if stage_identity(&target).is_ok_and(|current| current == installed)
                        && existing(root, &entry.path, is_bundle)?
                            .is_some_and(|current| current.same(&entry.after))
                    {
                        directory
                            .rename(temp_name, target_name, true)
                            .map_err(|e| fail("Could not restore the competing version", e))?;
                    }
                    return Err(format!(
                        "{} was edited during publication. The competing version was preserved.",
                        entry.path
                    ));
                }
            }
            directory.sync().map_err(|e| e.to_string())?;
        }
        if !existing(root, &entry.path, is_bundle)?
            .is_some_and(|content| content.same(&entry.after))
        {
            return Err(format!(
                "Could not verify the published content at {}.",
                entry.path
            ));
        }
        if let Some(staged) = existing(root, temp_relative, is_bundle)? {
            if !entry
                .before
                .as_ref()
                .is_some_and(|before| staged.same(before))
                && !staged.same(&entry.after)
            {
                return Err(format!(
                    "A competing version is preserved at {}.",
                    temp.display()
                ));
            }
            check_parent()?;
            directory
                .discard(temp_name, is_bundle)
                .and_then(|_| directory.sync())
                .map_err(|e| fail("Could not remove the verified staging copy", e))?;
        }
        record(entry)?;
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn run_journal(
    _: &Path,
    _: &Journal,
    _: Option<&Path>,
    _: Option<&StageIdentity>,
    _: impl FnMut(&WriteEntry) -> Result<(), String>,
) -> Result<(), String> {
    Err("Safe Forge publishing is currently qualified on macOS.".into())
}

fn journal_path(data: &Path, project_id: &str) -> Result<PathBuf, String> {
    if !project_id
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || c == b'-')
        || project_id.is_empty()
    {
        return Err("Invalid stored project identifier.".into());
    }
    Ok(data
        .join("publish-recovery")
        .join(format!("{project_id}.json")))
}

fn read_journal(path: &Path) -> Result<Option<Journal>, String> {
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map(Some)
            .map_err(|e| format!("Review the interrupted publish journal: {e}")),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(fail("Could not read the publish journal", e)),
    }
}

fn finish(
    data: &Path,
    path: &Path,
    root: &Path,
    journal: &Journal,
    db: &crate::persistence::Database,
    project_id: &str,
) -> Result<(), String> {
    run_journal(root, journal, path.parent(), None, |entry| {
        if let Some(profile_id) = &entry.profile_id {
            db.set_agent_profile_attachment(
                project_id,
                profile_id,
                "copy",
                &entry.path,
                &entry.after.fingerprint(),
            )?;
        }
        Ok(())
    })?;
    let archived = data
        .join("publish-recovery")
        .join(format!("completed-{}.json", journal.id));
    rename_checked(path, &archived, false)?;
    sync_parent(path.parent().expect("journal folder"))
}

#[tauri::command]
pub(crate) fn scan_forge_project(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Inventory, String> {
    let project = state.db.get_project(&project_id)?;
    let data = app_data(&app)?;
    let root = project_root(&project.workspace_path)?;
    let agent_root = agent_library::agent_library_root(&data)?;
    let mut inventory =
        project_setup::inspect(&project_id, &project.workspace_path, Some(&agent_root))?;
    let recovery_needed = journal_path(&data, &project_id)?.exists();
    if recovery_needed {
        inventory.warnings.push(
            "A publish was interrupted. Review or recover it before publishing again.".into(),
        );
    }
    let mut published = Vec::new();
    match read_lock(&root) {
        Ok((_, manifest)) => {
            for record in manifest["entries"].as_array().expect("validated") {
                let (Some(path), Some(owner), Some(previous)) = (
                    record["destination"].as_str(),
                    record["sourcePath"].as_str(),
                    record["fingerprint"].as_str(),
                ) else {
                    continue;
                };
                if record["sourceType"] != "forge-master" {
                    continue;
                }
                let Some((kind, id)) = owner.split_once(':') else {
                    continue;
                };
                if !matches!(kind, "agent" | "skill") {
                    continue;
                }
                let disposition = match (
                    existing(&root, path, kind == "skill"),
                    sources(&app, &state, &data, kind, id),
                ) {
                    (Ok(actual), Ok(source)) => source_status(
                        actual.as_ref(),
                        Some(previous),
                        record["completeFingerprint"].as_str(),
                        &source[0].content,
                    ),
                    _ => "needs-review",
                };
                published.push(Published {
                    kind: kind.into(),
                    id: id.into(),
                    path: path.into(),
                    status: disposition.into(),
                });
            }
        }
        Err(error) => inventory.warnings.push(error),
    }
    Ok(Inventory {
        inventory,
        published,
        recovery_needed,
    })
}

#[tauri::command]
pub(crate) fn preview_forge_publish(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    kind: String,
    id: String,
) -> Result<Preview, String> {
    let project = state.db.get_project(&project_id)?;
    let data = app_data(&app)?;
    let root = project_root(&project.workspace_path)?;
    let mut selected = sources(&app, &state, &data, &kind, &id)?;
    updater::use_tracked_destinations(&root, &mut selected)?;
    Ok(build_plan(&root, &state, &project_id, &selected)?.preview)
}

#[tauri::command]
pub(crate) async fn apply_forge_publish(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    kind: String,
    id: String,
    token: String,
) -> Result<Preview, String> {
    if !cfg!(target_os = "macos") {
        return Err("Safe Forge publishing is currently qualified on macOS.".into());
    }
    let _guard = state.recommendation_mutation_gate.lock().await;
    let _master = master_library::lock(&state.db)?;
    let project = state.db.get_project(&project_id)?;
    let data = app_data(&app)?;
    let path = journal_path(&data, &project_id)?;
    if read_journal(&path)?.is_some() {
        return Err("Recover the interrupted publish before starting a new one.".into());
    }
    let root = project_root(&project.workspace_path)?;
    let mut selected = sources(&app, &state, &data, &kind, &id)?;
    updater::use_tracked_destinations(&root, &mut selected)?;
    let plan = build_plan(&root, &state, &project_id, &selected)?;
    if plan.preview.token != token {
        return Err("The master or project changed after review. Preview the update again.".into());
    }
    if plan.preview.entries.iter().any(|entry| {
        !matches!(
            entry.status.as_str(),
            "new" | "missing" | "current" | "update"
        )
    }) {
        return Err("Review the project differences before publishing. Your local changes are still in place.".into());
    }
    commit_writes(&data, &path, &root, &state.db, &project_id, plan.writes)?;
    Ok(build_plan(&root, &state, &project_id, &selected)?.preview)
}

fn commit_writes(
    data: &Path,
    journal_file: &Path,
    root: &Path,
    db: &crate::persistence::Database,
    project_id: &str,
    writes: Vec<WriteEntry>,
) -> Result<(), String> {
    let writes: Vec<_> = writes
        .into_iter()
        .filter(|entry| {
            !entry
                .before
                .as_ref()
                .is_some_and(|before| before.same(&entry.after))
        })
        .collect();
    if writes.is_empty() {
        return Ok(());
    }
    let journal = Journal {
        id: Uuid::new_v4(),
        root: root.to_path_buf(),
        entries: writes,
    };
    let parent = journal_file.parent().expect("journal parent");
    fs::create_dir_all(parent).map_err(|e| fail("Could not prepare recovery folder", e))?;
    let prepared = journal_file.with_extension(format!("{}.tmp", journal.id));
    write_file(
        &prepared,
        &serde_json::to_vec(&journal).map_err(|e| e.to_string())?,
        0o600,
    )?;
    rename_checked(&prepared, journal_file, false)?;
    sync_parent(parent)?;
    finish(data, journal_file, root, &journal, db, project_id)
        .map_err(|e| format!("Publish needs recovery. {e}"))
}

#[tauri::command]
pub(crate) async fn recover_forge_publish(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Value, String> {
    let _guard = state.recommendation_mutation_gate.lock().await;
    let _master = master_library::lock(&state.db)?;
    let project = state.db.get_project(&project_id)?;
    let root = project_root(&project.workspace_path)?;
    let data = app_data(&app)?;
    let path = journal_path(&data, &project_id)?;
    let Some(journal) = read_journal(&path)? else {
        return Ok(json!({ "recovered": 0 }));
    };
    finish(&data, &path, &root, &journal, &state.db, &project_id)?;
    Ok(json!({ "recovered": journal.entries.len() }))
}

#[cfg(target_os = "macos")]
fn rollback_entry(
    root: &Path,
    journal_id: Uuid,
    index: usize,
    entry: &WriteEntry,
    owned: &StageIdentity,
) -> Result<bool, String> {
    let bundle = matches!(entry.after, Content::Bundle(_));
    let actual = existing(root, &entry.path, bundle);
    if !actual
        .as_ref()
        .ok()
        .and_then(Option::as_ref)
        .is_some_and(|value| value.same(&entry.after))
    {
        return Ok(false);
    }
    if let Some(original) = &entry.before {
        let reverse = Journal {
            id: Uuid::new_v4(),
            root: root.into(),
            entries: vec![WriteEntry {
                path: entry.path.clone(),
                before: Some(entry.after.clone()),
                after: original.clone(),
                profile_id: None,
                prior_attachment: None,
            }],
        };
        run_journal(root, &reverse, None, Some(owned), |_| Ok(()))?;
    } else {
        let path = Path::new(&entry.path);
        let parent_path = path.parent().ok_or("Invalid project destination.")?;
        let parent = secure_fs::Directory::open(root)
            .and_then(|directory| directory.descend(parent_path, false))
            .map_err(|e| fail("Could not reopen the reviewed folder", e))?;
        let leaf = path.file_name().ok_or("Invalid project destination.")?;
        let saved = format!(".forge-canceled-{journal_id}-{index}");
        parent
            .rename(leaf, saved.as_ref(), false)
            .map_err(|e| fail("Could not move the provisional copy", e))?;
        parent.sync().map_err(|e| e.to_string())?;
        let retained = parent_path.join(&saved);
        let moved = existing(
            root,
            retained.to_str().ok_or("Invalid recovery path.")?,
            bundle,
        );
        let same_identity =
            stage_identity(&root.join(&retained)).is_ok_and(|identity| &identity == owned);
        if !same_identity
            || !moved
                .as_ref()
                .ok()
                .and_then(Option::as_ref)
                .is_some_and(|value| value.same(&entry.after))
        {
            parent.rename(saved.as_ref(), leaf, false).map_err(|e| {
                format!(
                    "A competing edit was retained at {}. {e}",
                    retained.display()
                )
            })?;
            return Ok(false);
        }
        parent
            .discard(saved.as_ref(), bundle)
            .and_then(|()| parent.sync())
            .map_err(|e| fail("Could not clear the provisional copy", e))?;
    }
    Ok(true)
}

#[tauri::command]
pub(crate) async fn cancel_forge_publish(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
) -> Result<Value, String> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (app, state, project_id);
        Err("Safe Forge publishing is currently qualified on macOS.".into())
    }
    #[cfg(target_os = "macos")]
    {
        let _guard = state.recommendation_mutation_gate.lock().await;
        let _master = master_library::lock(&state.db)?;
        let project = state.db.get_project(&project_id)?;
        let root = project_root(&project.workspace_path)?;
        let data = app_data(&app)?;
        let path = journal_path(&data, &project_id)?;
        let Some(journal) = read_journal(&path)? else {
            return Ok(json!({"canceled": false}));
        };
        if root != journal.root {
            return Err("The original project folder is required for recovery.".into());
        }
        let mut restored = 0;
        for (index, entry) in journal.entries.iter().enumerate().rev() {
            let target = match path_in(&root, &entry.path, false) {
                Ok(target) => target,
                Err(_) => continue,
            };
            let Some(owned) = owned_identity(
                path.parent().expect("journal parent"),
                journal.id,
                index,
                &target,
            )?
            else {
                continue;
            };
            restored += usize::from(rollback_entry(&root, journal.id, index, entry, &owned)?);
            if let Some(profile) = &entry.profile_id {
                state.db.reconcile_canceled_forge_attachment(
                    &project_id,
                    profile,
                    &entry.path,
                    &entry.after.fingerprint(),
                    entry.prior_attachment.as_ref(),
                )?;
            }
        }
        let archived = path.with_file_name(format!("canceled-{}.json", journal.id));
        rename_checked(&path, &archived, false)?;
        sync_parent(path.parent().expect("journal parent"))?;
        Ok(json!({"canceled": true, "restored": restored}))
    }
}

#[tauri::command]
pub(crate) async fn open_forge_project_in_codex(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<(), String> {
    let project = state.db.get_project(&project_id)?;
    let root = project_root(&project.workspace_path)?;
    let launch = crate::codex_adapter::resolve_codex_launch()?;
    let mut command = crate::provider_executables::command(&launch.executable)?;
    let status = tokio::time::timeout(
        Duration::from_secs(20),
        command
            .kill_on_drop(true)
            .env("PATH", launch.path)
            .arg("app")
            .arg(root)
            .status(),
    )
    .await
    .map_err(|_| "Codex did not respond. Open the project manually in Codex.".to_string())?
    .map_err(|e| fail("Could not open Codex", e))?;
    if !status.success() {
        return Err("Codex could not open this project. Open the folder manually in Codex.".into());
    }
    Ok(())
}

#[derive(Serialize)]
pub(crate) struct ImportPreview {
    token: String,
    name: String,
    files: Vec<String>,
}

struct ImportSource {
    preview: ImportPreview,
    agent: Option<project_setup::ProjectAgentSource>,
    skill: Option<Content>,
    fingerprint: String,
}

fn import_source(
    root: &Path,
    project_id: &str,
    kind: &str,
    relative: &str,
) -> Result<ImportSource, String> {
    let target = path_in(root, relative, false)?;
    let mut source = match kind {
        "agent" => {
            let agent = project_setup::read_project_agent_source(
                root.to_str().ok_or("Invalid project folder.")?,
                relative,
            )?;
            ImportSource {
                preview: ImportPreview {
                    token: String::new(),
                    name: agent.name.clone(),
                    files: vec![relative.into()],
                },
                fingerprint: agent.fingerprint.clone(),
                agent: Some(agent),
                skill: None,
            }
        }
        "skill"
            if target.file_name().is_some_and(|value| value == "SKILL.md")
                && [".agents/skills", ".codex/skills", ".claude/skills"]
                    .iter()
                    .any(|prefix| {
                        Path::new(relative)
                            .strip_prefix(prefix)
                            .is_ok_and(|rest| rest.components().count() == 2)
                    }) =>
        {
            let folder = target.parent().ok_or("Invalid skill folder.")?;
            let meta = fs::symlink_metadata(folder).map_err(|e| e.to_string())?;
            if !meta.is_dir() || meta.file_type().is_symlink() {
                return Err("Choose a project-owned skill folder.".into());
            }
            let content = bundle(folder)?;
            let name = folder
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or("Invalid skill name.")?
                .to_string();
            skill_library::validate_new_skill_proposal(
                &name,
                &content.description().ok_or("Invalid skill instructions.")?,
            )?;
            let Content::Bundle(files) = &content else {
                unreachable!()
            };
            ImportSource {
                preview: ImportPreview {
                    token: String::new(),
                    name,
                    files: files.iter().map(|file| file.path.clone()).collect(),
                },
                fingerprint: content.complete_digest(),
                agent: None,
                skill: Some(content),
            }
        }
        _ => return Err("Choose a project-owned agent or skill from the scan.".into()),
    };
    source.preview.token = hash(
        &serde_json::to_vec(&json!([
            project_id,
            root,
            kind,
            relative,
            source.fingerprint
        ]))
        .map_err(|e| e.to_string())?,
    );
    Ok(source)
}

#[tauri::command]
pub(crate) fn preview_forge_import(
    state: State<'_, AppState>,
    project_id: String,
    kind: String,
    path: String,
) -> Result<ImportPreview, String> {
    let project = state.db.get_project(&project_id)?;
    let root = project_root(&project.workspace_path)?;
    Ok(import_source(&root, &project_id, &kind, &path)?.preview)
}

#[tauri::command]
pub(crate) fn apply_forge_import(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    kind: String,
    path: String,
    token: String,
    new_name: Option<String>,
) -> Result<Value, String> {
    let _guard = master_library::lock(&state.db)?;
    let project = state.db.get_project(&project_id)?;
    let root = project_root(&project.workspace_path)?;
    let mut source = import_source(&root, &project_id, &kind, &path)?;
    if source.preview.token != token {
        return Err("The project definition changed after review. Preview it again.".into());
    }
    let renamed = new_name
        .as_deref()
        .map(str::trim)
        .filter(|name| !name.is_empty() && *name != source.preview.name);
    if let Some(name) = renamed {
        if let Some(agent) = &mut source.agent {
            agent_profiles::validate_identity(name, &agent.description, &agent.instructions)?;
            agent.contents =
                agent_library::rename_imported_source(&agent.provider, &agent.contents, name)?;
            agent.name = name.to_owned();
        } else if let Some(Content::Bundle(files)) = &mut source.skill {
            let definition = files
                .iter_mut()
                .find(|file| file.path == "SKILL.md")
                .ok_or("The skill bundle needs a SKILL.md file.")?;
            let old =
                std::str::from_utf8(&definition.contents).map_err(|error| error.to_string())?;
            let updated = skill_library::replace_skill_name(old, name)?;
            skill_library::validate_new_skill_proposal(name, &updated)?;
            definition.contents = updated.into_bytes();
        }
        source.preview.name = name.to_owned();
    }
    let data = app_data(&app)?;
    use master_library::MasterKind;
    let id = if let Some(agent) = source.agent {
        let profile = state.db.create_master_agent_profile(
            &agent.name,
            &agent.description,
            &agent.instructions,
            &agent.sandbox_mode,
            8,
            24_000,
            1_800,
            50,
            &Default::default(),
        )?;
        let file_name = if renamed.is_some() {
            let file_name = agent_library::managed_file_name(&profile.id);
            if agent.provider == "claude" {
                file_name.replace(".toml", ".md")
            } else {
                file_name
            }
        } else {
            agent.file_name
        };
        let result = agent_library::preserve_project_agent(
            &data,
            &profile.id,
            &agent.provider,
            &file_name,
            &agent.contents,
        )
        .and_then(|_| {
            master_library::register_master_revision(
                &state.db,
                &data,
                MasterKind::Agent,
                &profile.id,
                "created",
            )
        });
        if let Err(error) = result {
            let cleanup = agent_library::remove_preserved_agent(&data, &profile.id)
                .and_then(|()| state.db.delete_agent_profile(&profile.id));
            return Err(match cleanup {
                Ok(()) => error,
                Err(rollback) => format!("{error} The import also needs recovery: {rollback}"),
            });
        }
        profile.id
    } else {
        let skill = source.skill.ok_or("Could not resolve skill folder.")?;
        import_skill(&state.db, &data, &source.preview.name, &skill)?
    };
    Ok(json!({ "id": id }))
}

#[cfg(target_os = "macos")]
fn import_skill(
    db: &crate::persistence::Database,
    data: &Path,
    name: &str,
    skill: &Content,
) -> Result<String, String> {
    let root = skill_library::managed_global_root(data)?;
    let relative = format!(".agents/skills/{name}");
    let parent = secure_fs::Directory::open(&root)
        .and_then(|root| root.descend(Path::new(".agents/skills"), true))
        .map_err(|e| e.to_string())?;
    let destination = root.join(&relative);
    let before = existing(&root, &relative, true)?;
    if let Some(before) = &before
        && !before.same(skill)
    {
        return Err("Your library already has a different skill with that name.".into());
    }
    let temp = format!(".cnerd-master-import-{}", Uuid::new_v4());
    if before.is_none() {
        stage(&parent, temp.as_ref(), skill)?;
        parent
            .rename(temp.as_ref(), name.as_ref(), false)
            .map_err(|e| fail("Skill import destination changed", e))?;
        parent.sync().map_err(|e| e.to_string())?;
    }
    let saved = master_library::master_skill_id(data, &destination).and_then(|id| {
        master_library::register_master_revision(
            db,
            data,
            master_library::MasterKind::Skill,
            &id,
            "created",
        )?;
        Ok(id)
    });
    match saved {
        Err(error) if before.is_none() => {
            // Keep the verified addition available for recovery without leaving
            // it active or disturbing a competing library edit.
            if existing(&root, &relative, true)?.is_some_and(|current| current.same(skill)) {
                parent
                    .rename(name.as_ref(), temp.as_ref(), false)
                    .and_then(|()| parent.sync())
                    .map_err(|e| format!("{error}. Import recovery: {e}"))?;
                return Err(format!(
                    "{error}. The imported copy was retained at .agents/skills/{temp}."
                ));
            }
            Err(format!(
                "{error}. The managed destination changed and was preserved."
            ))
        }
        result => result,
    }
}

#[cfg(not(target_os = "macos"))]
fn import_skill(
    _: &crate::persistence::Database,
    _: &Path,
    _: &str,
    _: &Content,
) -> Result<String, String> {
    Err("Simple project skill imports are currently qualified on macOS.".into())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    fn fixture() -> PathBuf {
        let path = std::env::temp_dir().join(format!("forge-publish-test-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        fs::canonicalize(path).unwrap()
    }

    #[test]
    fn compares_master_base_and_project_copy() {
        assert_eq!(status(None, None, "new"), "new");
        assert_eq!(status(Some("old"), Some("old"), "new"), "update");
        assert_eq!(status(Some("local"), Some("old"), "old"), "edited");
        assert_eq!(status(Some("local"), Some("old"), "new"), "conflict");
        assert_eq!(status(None, Some("old"), "new"), "missing");
        assert_eq!(status(Some("new"), None, "new"), "needs-review");
    }

    #[test]
    fn continuation_is_idempotent_and_preserves_a_competing_edit() {
        let root = fixture();
        let journal = Journal {
            id: Uuid::new_v4(),
            root: root.clone(),
            entries: vec![
                WriteEntry {
                    path: ".codex/agents/a.toml".into(),
                    before: None,
                    after: Content::File(b"agent one".to_vec()),
                    profile_id: None,
                    prior_attachment: None,
                },
                WriteEntry {
                    path: ".codex/agents/b.toml".into(),
                    before: None,
                    after: Content::File(b"agent two".to_vec()),
                    profile_id: None,
                    prior_attachment: None,
                },
            ],
        };
        assert!(
            run_journal(&root, &journal, None, None, |_| Err(
                "unavailable database".into()
            ))
            .is_err()
        );
        assert!(root.join(".codex/agents/a.toml").exists());
        assert!(!root.join(".codex/agents/b.toml").exists());
        fs::write(root.join(".codex/agents/b.toml"), b"another user's edit").unwrap();
        assert!(run_journal(&root, &journal, None, None, |_| Ok(())).is_err());
        assert_eq!(
            fs::read(root.join(".codex/agents/b.toml")).unwrap(),
            b"another user's edit"
        );
        fs::remove_file(root.join(".codex/agents/b.toml")).unwrap();
        run_journal(&root, &journal, None, None, |_| Ok(())).unwrap();
        run_journal(&root, &journal, None, None, |_| Ok(())).unwrap();
        assert_eq!(
            fs::read(root.join(".codex/agents/b.toml")).unwrap(),
            b"agent two"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancel_restores_only_verified_entries_and_keeps_local_edit() {
        let root = fixture();
        let id = Uuid::new_v4();
        let entry = WriteEntry {
            path: "agent.toml".into(),
            before: Some(Content::File(b"earlier".to_vec())),
            after: Content::File(b"published".to_vec()),
            profile_id: None,
            prior_attachment: None,
        };
        let file = root.join("agent.toml");
        fs::write(&file, b"local").unwrap();
        assert!(!rollback_entry(&root, id, 0, &entry, &stage_identity(&file).unwrap()).unwrap());
        assert_eq!(fs::read(&file).unwrap(), b"local");
        fs::write(&file, b"published").unwrap();
        assert!(rollback_entry(&root, id, 0, &entry, &stage_identity(&file).unwrap()).unwrap());
        assert_eq!(fs::read(&file).unwrap(), b"earlier");
        assert!(!rollback_entry(&root, id, 0, &entry, &stage_identity(&file).unwrap()).unwrap());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn cancel_keeps_an_identical_file_replacing_the_owned_inode() {
        let root = fixture();
        let target = root.join("agent.toml");
        let other = root.join("other");
        fs::write(&target, b"same").unwrap();
        let owned = stage_identity(&target).unwrap();
        fs::write(&other, b"same").unwrap();
        fs::rename(&other, &target).unwrap();
        for before in [None, Some(Content::File(b"prior".to_vec()))] {
            let entry = WriteEntry {
                path: "agent.toml".into(),
                before,
                after: Content::File(b"same".to_vec()),
                profile_id: None,
                prior_attachment: None,
            };
            assert!(!rollback_entry(&root, Uuid::new_v4(), 0, &entry, &owned).unwrap_or(false));
            assert_eq!(fs::read(&target).unwrap(), b"same");
            assert!(stage_identity(&target).unwrap() != owned);
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn exact_external_bytes_are_not_owned_by_an_unapplied_journal() {
        let root = fixture();
        let progress = root.join("progress");
        fs::create_dir(&progress).unwrap();
        let journal = Journal {
            id: Uuid::new_v4(),
            root: root.clone(),
            entries: vec![WriteEntry {
                path: "agent.toml".into(),
                before: None,
                after: Content::File(b"same".to_vec()),
                profile_id: None,
                prior_attachment: None,
            }],
        };
        let target = root.join("agent.toml");
        fs::write(&target, b"same").unwrap();
        assert!(
            owned_identity(&progress, journal.id, 0, &target)
                .unwrap()
                .is_none()
        );
        assert!(run_journal(&root, &journal, Some(&progress), None, |_| Ok(())).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"same");
        fs::remove_file(&target).unwrap();
        run_journal(&root, &journal, Some(&progress), None, |_| Ok(())).unwrap();
        assert!(
            owned_identity(&progress, journal.id, 0, &target)
                .unwrap()
                .is_some()
        );
        run_journal(&root, &journal, Some(&progress), None, |_| Ok(())).unwrap();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reads_skills_with_paths_that_sort_differently_by_string_and_components() {
        let root = fixture();
        fs::create_dir(root.join("a")).unwrap();
        fs::write(root.join("SKILL.md"), "skill").unwrap();
        fs::write(root.join("a-first.txt"), "root").unwrap();
        fs::write(root.join("a/script"), "nested").unwrap();
        let content = bundle(&root).unwrap();
        assert_eq!(
            content.fingerprint(),
            skill_library::skill_bundle_fingerprint(&root).unwrap().0
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn interrupted_stage_is_quarantined_and_rebuilt() {
        let root = fixture();
        let id = Uuid::new_v4();
        let interrupted = root.join(format!(".forge-stage-{id}-0"));
        fs::write(&interrupted, b"partial").unwrap();
        let journal = Journal {
            id,
            root: root.clone(),
            entries: vec![WriteEntry {
                path: "agent.toml".into(),
                before: None,
                after: Content::File(b"complete".to_vec()),
                profile_id: None,
                prior_attachment: None,
            }],
        };
        run_journal(&root, &journal, None, None, |_| Ok(())).unwrap();
        assert_eq!(fs::read(root.join("agent.toml")).unwrap(), b"complete");
        assert!(fs::read_dir(&root).unwrap().any(|entry| {
            entry
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(".forge-recovery-")
        }));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn refuses_linked_parent_and_checks_bundle_modes() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let root = fixture();
        let other = fixture();
        symlink(&other, root.join(".codex")).unwrap();
        assert!(path_in(&root, ".codex/agents/a.toml", true).is_err());
        assert!(!other.join("agents").exists());
        let skill = root.join("example");
        fs::create_dir(&skill).unwrap();
        fs::write(skill.join("SKILL.md"), "description").unwrap();
        let original = bundle(&skill).unwrap();
        fs::set_permissions(skill.join("SKILL.md"), fs::Permissions::from_mode(0o755)).unwrap();
        let updated = bundle(&skill).unwrap();
        assert_eq!(original.fingerprint(), updated.fingerprint());
        assert_ne!(original.complete_digest(), updated.complete_digest());
        fs::create_dir(skill.join("empty")).unwrap();
        assert!(bundle(&skill).is_err());
        fs::remove_dir_all(root).unwrap();
        fs::remove_dir_all(other).unwrap();
    }
}
