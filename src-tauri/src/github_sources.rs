use std::{
    fs::{self, File},
    io::{Cursor, Write},
    path::{Component, Path, PathBuf},
    time::Duration,
};

use chrono::Utc;
use reqwest::{Client, StatusCode, Url, redirect::Policy};
use serde_json::Value;
use uuid::Uuid;
use zip::ZipArchive;

use crate::{
    bundled_skills::{self, PortableSourceRecord},
    core::{
        GitHubSourceBundleFile, GitHubSourceDocument, GitHubSourceInspection, GitHubSourceItem,
        GitHubSourceItemDetail, LibraryImportResult, SourceFinding,
    },
    persistence::Database,
    skill_library,
};

const MAX_ARCHIVE_BYTES: u64 = 128 * 1024 * 1024;
const MAX_EXTRACTED_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ARCHIVE_FILES: usize = 2_000;
const MAX_ARCHIVE_ENTRIES: usize = 50_000;
const MAX_ARCHIVE_DEPTH: usize = 20;
const MAX_FINDINGS: usize = 200;
const MAX_DETAIL_PREVIEW_BYTES: usize = 96 * 1024;
const MAX_DETAIL_FILES: usize = 500;

#[derive(Debug, Default, PartialEq, Eq)]
struct ArchiveExtractionReport {
    ignored_symlinks: Vec<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedGitHubUrl {
    pub owner: String,
    pub repository: String,
    pub suggested_ref: String,
    pub suggested_path: String,
}

pub fn parse_github_url(input: &str) -> Result<ParsedGitHubUrl, String> {
    let url = Url::parse(input.trim())
        .map_err(|_| "Enter a complete public GitHub repository URL.".to_string())?;
    if url.scheme() != "https" || url.host_str() != Some("github.com") {
        return Err("Only public https://github.com repository URLs are supported.".to_string());
    }
    if url.username() != "" || url.password().is_some() || url.port().is_some() {
        return Err("GitHub URLs cannot include credentials or a custom port.".to_string());
    }
    let parts = url
        .path_segments()
        .ok_or_else(|| "The GitHub repository path is missing.".to_string())?
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    if parts.len() < 2 {
        return Err("Use a GitHub URL containing an owner and repository.".to_string());
    }
    let owner = parts[0];
    let repository = parts[1].strip_suffix(".git").unwrap_or(parts[1]);
    if !valid_slug(owner) || !valid_slug(repository) {
        return Err("The GitHub owner or repository name is invalid.".to_string());
    }
    let (suggested_ref, suggested_path) = if parts.get(2) == Some(&"tree") {
        (
            parts.get(3).copied().unwrap_or_default().to_string(),
            parts.get(4..).unwrap_or_default().join("/"),
        )
    } else if parts.len() == 2 {
        (String::new(), String::new())
    } else {
        return Err("Use a repository URL or an ordinary /tree/<ref>/<path> URL.".to_string());
    };
    Ok(ParsedGitHubUrl {
        owner: owner.to_string(),
        repository: repository.to_string(),
        suggested_ref,
        suggested_path,
    })
}

pub async fn inspect(
    db: &Database,
    app_data_root: &Path,
    project_id: &str,
    workspace_path: &str,
    repository_url: &str,
    requested_ref: &str,
    selected_path: &str,
) -> Result<GitHubSourceInspection, String> {
    let parsed = parse_github_url(repository_url)?;
    let selected_path = normalize_relative_path(if selected_path.trim().is_empty() {
        &parsed.suggested_path
    } else {
        selected_path
    })?;
    let client = github_client()?;
    let repository = get_json(
        &client,
        api_url(&["repos", &parsed.owner, &parsed.repository])?,
    )
    .await?;
    let effective_ref = if requested_ref.trim().is_empty() {
        if !parsed.suggested_ref.is_empty() {
            parsed.suggested_ref.clone()
        } else {
            repository
                .get("default_branch")
                .and_then(Value::as_str)
                .ok_or_else(|| "GitHub did not report a default branch.".to_string())?
                .to_string()
        }
    } else {
        requested_ref.trim().to_string()
    };
    if effective_ref.len() > 255 || effective_ref.chars().any(char::is_control) {
        return Err("The GitHub ref is invalid.".to_string());
    }
    let commit = get_json(
        &client,
        api_url(&[
            "repos",
            &parsed.owner,
            &parsed.repository,
            "commits",
            &effective_ref,
        ])?,
    )
    .await?;
    let resolved_commit = commit
        .get("sha")
        .and_then(Value::as_str)
        .filter(|sha| sha.len() == 40 && sha.chars().all(|character| character.is_ascii_hexdigit()))
        .ok_or_else(|| "GitHub did not return an immutable commit SHA.".to_string())?
        .to_string();
    let signature_status = signature_status(&commit);
    let license = repository
        .pointer("/license/spdx_id")
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty() && *value != "NOASSERTION")
        .unwrap_or("Not detected")
        .to_string();

    let archive_url = api_url(&[
        "repos",
        &parsed.owner,
        &parsed.repository,
        "zipball",
        &resolved_commit,
    ])?;
    let archive = download_archive(&client, archive_url).await?;
    let source_id = Uuid::new_v4().to_string();
    let quarantine = app_data_root
        .join("source-quarantine")
        .join(&source_id)
        .join("content");
    fs::create_dir_all(&quarantine)
        .map_err(|error| format!("The source quarantine could not be created: {error}"))?;
    let extraction = match extract_archive(&archive, &quarantine, Some(&selected_path)) {
        Ok(report) => report,
        Err(error) => {
            let _ = fs::remove_dir_all(
                quarantine
                    .parent()
                    .ok_or_else(|| "The source quarantine path is invalid.".to_string())?,
            );
            return Err(error);
        }
    };
    let selected_root = if selected_path.as_os_str().is_empty() {
        quarantine.clone()
    } else {
        quarantine.join(&selected_path)
    };
    let selected_root = fs::canonicalize(&selected_root).map_err(|_| {
        "The selected path does not exist at the resolved GitHub commit.".to_string()
    })?;
    let quarantine = fs::canonicalize(&quarantine)
        .map_err(|error| format!("The source quarantine could not be resolved: {error}"))?;
    if !selected_root.starts_with(&quarantine) || !selected_root.is_dir() {
        return Err(
            "The selected GitHub path must resolve to a folder in the archive.".to_string(),
        );
    }

    let inventory = skill_library::scan(
        project_id,
        workspace_path,
        &[selected_root.to_string_lossy().to_string()],
    )?;
    let previous = db.list_github_sources(project_id)?;
    let mut findings = Vec::new();
    if license == "Not detected" {
        push_finding(
            &mut findings,
            "warning",
            "license",
            "GitHub did not report a repository license. Confirm reuse terms before importing.",
            "repository",
        );
    } else {
        push_finding(
            &mut findings,
            "informational",
            "license",
            &format!("GitHub reports the repository license as {license}."),
            "repository",
        );
    }
    push_finding(
        &mut findings,
        "informational",
        "signature",
        &signature_status,
        "resolved commit",
    );
    for path in &extraction.ignored_symlinks {
        push_finding(
            &mut findings,
            "warning",
            "symbolic-link",
            "CNERD ignored symbolic links; they were not followed, extracted, or included in imports.",
            &path.to_string_lossy().replace('\\', "/"),
        );
    }
    for warning in inventory.warnings {
        push_finding(
            &mut findings,
            "warning",
            "structure",
            &warning,
            "selected path",
        );
    }

    let mut items = Vec::new();
    for candidate in inventory.items {
        let local_source = PathBuf::from(&candidate.source_path);
        let source_relative = local_source
            .strip_prefix(&quarantine)
            .map_err(|_| "A discovered definition escaped the source quarantine.".to_string())?
            .to_path_buf();
        let source_path = source_relative.to_string_lossy().replace('\\', "/");
        let mut item_findings = review_definition(&local_source, &quarantine)?;
        for path in extraction
            .ignored_symlinks
            .iter()
            .filter(|path| path.starts_with(&source_relative))
        {
            push_finding(
                &mut item_findings,
                "structurally-blocked",
                "symbolic-link",
                "The bundle contains a symbolic link that was not extracted.",
                &path.to_string_lossy().replace('\\', "/"),
            );
        }
        for finding in &item_findings {
            merge_finding(&mut findings, finding.clone());
        }
        let structurally_blocked = !candidate.valid
            || item_findings
                .iter()
                .any(|finding| finding.severity == "structurally-blocked");
        let prior_review = previous.iter().find_map(|source| {
            if source.owner != parsed.owner || source.repository != parsed.repository {
                return None;
            }
            source
                .items
                .iter()
                .find(|item| item.source_path == source_path && item.review_status == "reviewed")
                .map(|item| (source, item))
        });
        let review_status = if structurally_blocked {
            "blocked"
        } else if let Some((prior_source, prior)) = prior_review {
            if prior.fingerprint == candidate.fingerprint
                && prior_source.resolved_commit == resolved_commit
            {
                "reviewed"
            } else {
                "changed"
            }
        } else if item_findings
            .iter()
            .any(|finding| finding.severity != "informational")
        {
            "findings"
        } else {
            "unreviewed"
        };
        items.push(GitHubSourceItem {
            id: format!(
                "{}:{}:{}",
                candidate.kind,
                &candidate.fingerprint[..12],
                items.len()
            ),
            kind: candidate.kind,
            provider: candidate.provider,
            name: candidate.name,
            source_path,
            destination_path: candidate.destination_path,
            fingerprint: candidate.fingerprint,
            file_count: candidate.file_count,
            size_bytes: candidate.size_bytes,
            project_state: candidate.project_state,
            review_status: review_status.to_string(),
            findings: item_findings,
            structurally_blocked,
        });
    }
    if items.is_empty() {
        push_finding(
            &mut findings,
            "informational",
            "discovery",
            "No supported SKILL.md bundles or provider agent files were found in the selected path.",
            &selected_path.to_string_lossy(),
        );
    }
    let state = if items.iter().any(|item| item.review_status == "changed") {
        "changed"
    } else if findings
        .iter()
        .any(|finding| finding.severity != "informational")
    {
        "findings"
    } else {
        "unreviewed"
    };
    let inspection = GitHubSourceInspection {
        id: source_id,
        project_id: project_id.to_string(),
        repository_url: format!("https://github.com/{}/{}", parsed.owner, parsed.repository),
        owner: parsed.owner,
        repository: parsed.repository,
        requested_ref: effective_ref,
        resolved_commit,
        selected_path: selected_path.to_string_lossy().replace('\\', "/"),
        license,
        signature_status,
        state: state.to_string(),
        findings,
        items,
        inspected_at: Utc::now().to_rfc3339(),
    };
    db.save_github_source(&inspection, &quarantine.to_string_lossy())?;
    Ok(inspection)
}

pub fn item_detail(
    db: &Database,
    project_id: &str,
    source_id: &str,
    item_id: &str,
) -> Result<GitHubSourceItemDetail, String> {
    let (inspection, quarantine_path) = db.get_github_source(source_id)?;
    if inspection.project_id != project_id {
        return Err("Choose an inspected source from this project.".to_string());
    }
    let item = inspection
        .items
        .iter()
        .find(|candidate| candidate.id == item_id)
        .ok_or_else(|| "The inspected definition is no longer available.".to_string())?;
    let quarantine = fs::canonicalize(&quarantine_path)
        .map_err(|error| format!("The source quarantine could not be opened: {error}"))?;
    let source = fs::canonicalize(quarantine.join(&item.source_path))
        .map_err(|error| format!("The inspected definition could not be opened: {error}"))?;
    if !source.starts_with(&quarantine) {
        return Err("The inspected definition escaped its source quarantine.".to_string());
    }
    let (bundle_root, definition_path) = if item.kind == "skill" {
        (source.clone(), source.join("SKILL.md"))
    } else {
        (
            source
                .parent()
                .ok_or_else(|| "The inspected definition has no parent folder.".to_string())?
                .to_path_buf(),
            source.clone(),
        )
    };
    let mut documents = vec![read_source_document(
        if item.kind == "skill" {
            "SKILL.md"
        } else {
            "Definition"
        },
        &definition_path,
        &quarantine,
    )?];
    if let Some(readme) = find_readme(&bundle_root)? {
        if readme != definition_path {
            documents.push(read_source_document("Skill README", &readme, &quarantine)?);
        }
    }
    let selected_root = if inspection.selected_path.is_empty() {
        quarantine.clone()
    } else {
        fs::canonicalize(quarantine.join(&inspection.selected_path))
            .map_err(|error| format!("The selected source folder could not be opened: {error}"))?
    };
    if selected_root.starts_with(&quarantine)
        && let Some(readme) = find_readme(&selected_root)?
        && !documents.iter().any(|document| {
            quarantine.join(&document.path).canonicalize().ok().as_ref() == Some(&readme)
        })
    {
        documents.push(read_source_document(
            "Repository README",
            &readme,
            &quarantine,
        )?);
    }
    let (files, files_truncated) = source_bundle_files(&bundle_root, &quarantine)?;
    Ok(GitHubSourceItemDetail {
        source_id: source_id.to_string(),
        item_id: item_id.to_string(),
        fingerprint: item.fingerprint.clone(),
        documents,
        files,
        files_truncated,
    })
}

fn read_source_document(
    label: &str,
    path: &Path,
    quarantine: &Path,
) -> Result<GitHubSourceDocument, String> {
    let bytes = fs::read(path)
        .map_err(|error| format!("The inspected source document could not be read: {error}"))?;
    let truncated = bytes.len() > MAX_DETAIL_PREVIEW_BYTES;
    let preview = &bytes[..bytes.len().min(MAX_DETAIL_PREVIEW_BYTES)];
    let relative = path
        .strip_prefix(quarantine)
        .map_err(|_| "The source document escaped its quarantine.".to_string())?;
    Ok(GitHubSourceDocument {
        label: label.to_string(),
        path: relative.to_string_lossy().replace('\\', "/"),
        contents: String::from_utf8_lossy(preview).into_owned(),
        truncated,
    })
}

fn find_readme(directory: &Path) -> Result<Option<PathBuf>, String> {
    if !directory.is_dir() {
        return Ok(None);
    }
    let mut entries = fs::read_dir(directory)
        .map_err(|error| format!("The source folder could not be read: {error}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| format!("The source folder could not be read: {error}"))?;
    entries.sort_by_key(|entry| entry.file_name());
    Ok(entries.into_iter().find_map(|entry| {
        let kind = entry.file_type().ok()?;
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        (kind.is_file() && (name == "readme" || name.starts_with("readme."))).then(|| entry.path())
    }))
}

fn source_bundle_files(
    bundle_root: &Path,
    quarantine: &Path,
) -> Result<(Vec<GitHubSourceBundleFile>, bool), String> {
    if bundle_root.is_file() {
        let relative = bundle_root
            .strip_prefix(quarantine)
            .map_err(|_| "The source file escaped its quarantine.".to_string())?;
        return Ok((
            vec![GitHubSourceBundleFile {
                path: relative.to_string_lossy().replace('\\', "/"),
                size_bytes: fs::metadata(bundle_root)
                    .map_err(|error| format!("The source file could not be inspected: {error}"))?
                    .len(),
            }],
            false,
        ));
    }
    let mut files = Vec::new();
    let mut stack = vec![bundle_root.to_path_buf()];
    let mut truncated = false;
    while let Some(directory) = stack.pop() {
        let mut entries = fs::read_dir(&directory)
            .map_err(|error| format!("The source bundle could not be read: {error}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| format!("The source bundle could not be read: {error}"))?;
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            if files.len() >= MAX_DETAIL_FILES {
                truncated = true;
                break;
            }
            let kind = entry
                .file_type()
                .map_err(|error| format!("A source file could not be inspected: {error}"))?;
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                stack.push(entry.path());
            } else if kind.is_file() {
                let path = entry.path();
                let relative = path
                    .strip_prefix(quarantine)
                    .map_err(|_| "A source file escaped its quarantine.".to_string())?;
                files.push(GitHubSourceBundleFile {
                    path: relative.to_string_lossy().replace('\\', "/"),
                    size_bytes: entry
                        .metadata()
                        .map_err(|error| format!("A source file could not be inspected: {error}"))?
                        .len(),
                });
            }
        }
        if truncated {
            break;
        }
    }
    files.sort_by(|left, right| left.path.cmp(&right.path));
    Ok((files, truncated))
}

pub fn import_item(
    db: &Database,
    app_data_root: &Path,
    workspace_path: &str,
    project_id: &str,
    source_id: &str,
    item_id: &str,
    replace: bool,
) -> Result<LibraryImportResult, String> {
    let (inspection, quarantine_path) = db.get_github_source(source_id)?;
    if inspection.project_id != project_id {
        return Err("Choose a reviewed source from this project.".to_string());
    }
    let item = inspection
        .items
        .iter()
        .find(|item| item.id == item_id)
        .ok_or_else(|| "The selected source item is no longer available.".to_string())?;
    if item.structurally_blocked {
        return Err("Structurally blocked definitions cannot be imported.".to_string());
    }
    if item.review_status != "reviewed" {
        return Err(
            "Review and acknowledge this exact commit and fingerprint before importing."
                .to_string(),
        );
    }
    let quarantine = fs::canonicalize(&quarantine_path).map_err(|_| {
        "The quarantined source is no longer available. Inspect it again.".to_string()
    })?;
    let source = fs::canonicalize(quarantine.join(&item.source_path))
        .map_err(|_| "The quarantined definition is no longer available.".to_string())?;
    if !source.starts_with(&quarantine) {
        return Err("The quarantined definition path is unsafe.".to_string());
    }
    let result = skill_library::import(
        workspace_path,
        &[quarantine.to_string_lossy().to_string()],
        &source.to_string_lossy(),
        &item.fingerprint,
        replace,
        app_data_root,
    )?;
    if let Err(lock_error) = bundled_skills::record_portable_source(
        workspace_path,
        PortableSourceRecord {
            definition_kind: &item.kind,
            provider: &item.provider,
            destination: &item.destination_path,
            source_type: "github-public",
            source_url: &inspection.repository_url,
            source_path: &item.source_path,
            version: &inspection.resolved_commit,
            fingerprint: &result.fingerprint,
            license: &inspection.license,
            resolved_commit: Some(&inspection.resolved_commit),
        },
    ) {
        return match skill_library::rollback_import(&item.kind, &result) {
            Ok(()) => Err(format!(
                "The import was rolled back because provenance could not be recorded: {lock_error}"
            )),
            Err(rollback_error) => Err(format!(
                "Provenance failed after import ({lock_error}), and rollback also failed ({rollback_error}). Restore the backup manually."
            )),
        };
    }
    db.mark_github_source_item_installed(source_id, item_id)?;
    Ok(result)
}

pub fn source_review_payload(
    db: &Database,
    source_id: &str,
    project_id: &str,
    item_ids: &[String],
) -> Result<(GitHubSourceInspection, String), String> {
    if item_ids.is_empty() || item_ids.len() > 12 {
        return Err("Select between 1 and 12 definitions for optional AI review.".to_string());
    }
    let (inspection, quarantine_path) = db.get_github_source(source_id)?;
    if inspection.project_id != project_id {
        return Err("Choose a public source from this project.".to_string());
    }
    let quarantine = fs::canonicalize(quarantine_path).map_err(|_| {
        "The source quarantine is no longer available. Inspect it again.".to_string()
    })?;
    let mut payload = format!(
        "Repository: {}\nResolved commit: {}\nLicense context: {}\nSignature context: {}\n\n",
        inspection.repository_url,
        inspection.resolved_commit,
        inspection.license,
        inspection.signature_status
    );
    for item_id in item_ids {
        let item = inspection
            .items
            .iter()
            .find(|item| &item.id == item_id)
            .ok_or_else(|| "A selected source item is no longer available.".to_string())?;
        if item.structurally_blocked {
            return Err(
                "Structurally blocked definitions cannot be sent for AI review.".to_string(),
            );
        }
        let source = fs::canonicalize(quarantine.join(&item.source_path))
            .map_err(|_| "A selected quarantined definition is no longer available.".to_string())?;
        if !source.starts_with(&quarantine) {
            return Err("A selected quarantined definition path is unsafe.".to_string());
        }
        let definition = if source.is_dir() {
            source.join("SKILL.md")
        } else {
            source
        };
        let bytes = fs::read(&definition)
            .map_err(|error| format!("A selected definition could not be read: {error}"))?;
        let remaining = (96 * 1024_usize).saturating_sub(payload.len());
        if remaining == 0 {
            break;
        }
        let slice = &bytes[..bytes.len().min(remaining)];
        let contents = String::from_utf8_lossy(slice);
        payload.push_str(&format!(
            "--- {} ({}, {}, fingerprint {}) ---\n{}\n\nDeterministic findings: {}\n\n",
            item.source_path,
            item.kind,
            item.provider,
            item.fingerprint,
            contents,
            serde_json::to_string(&item.findings).unwrap_or_else(|_| "[]".to_string())
        ));
    }
    Ok((inspection, payload))
}

fn github_client() -> Result<Client, String> {
    Client::builder()
        .user_agent("CNERD-FORGE/0.1")
        .timeout(Duration::from_secs(25))
        .connect_timeout(Duration::from_secs(10))
        .redirect(Policy::custom(|attempt| {
            if attempt.previous().len() >= 5 {
                return attempt.stop();
            }
            let allowed = attempt.url().scheme() == "https"
                && matches!(
                    attempt.url().host_str(),
                    Some("api.github.com" | "github.com" | "codeload.github.com")
                );
            if allowed {
                attempt.follow()
            } else {
                attempt.stop()
            }
        }))
        .build()
        .map_err(|error| format!("The GitHub client could not be created: {error}"))
}

fn api_url(segments: &[&str]) -> Result<Url, String> {
    let mut url = Url::parse("https://api.github.com/")
        .map_err(|error| format!("The GitHub API URL is invalid: {error}"))?;
    url.path_segments_mut()
        .map_err(|_| "The GitHub API URL cannot accept path segments.".to_string())?
        .extend(segments);
    Ok(url)
}

async fn get_json(client: &Client, url: Url) -> Result<Value, String> {
    let response = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .send()
        .await
        .map_err(|error| format!("GitHub could not be reached: {error}"))?;
    if !response.status().is_success() {
        return Err(github_error(response).await);
    }
    response
        .json::<Value>()
        .await
        .map_err(|error| format!("GitHub returned invalid metadata: {error}"))
}

async fn download_archive(client: &Client, url: Url) -> Result<Vec<u8>, String> {
    let response = client
        .get(url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|error| format!("The pinned GitHub archive could not be downloaded: {error}"))?;
    if !response.status().is_success() {
        return Err(github_error(response).await);
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_ARCHIVE_BYTES)
    {
        return Err(format!(
            "The GitHub archive exceeds the {} MB download limit.",
            MAX_ARCHIVE_BYTES / (1024 * 1024)
        ));
    }
    crate::bounded_http::read(response, MAX_ARCHIVE_BYTES as usize).await.map_err(|_|format!("The GitHub archive exceeds its download limit or could not be read ({} MB maximum).",MAX_ARCHIVE_BYTES/(1024*1024)))
}

async fn github_error(response: reqwest::Response) -> String {
    let status = response.status();
    let rate_limited = status == StatusCode::FORBIDDEN
        && response
            .headers()
            .get("x-ratelimit-remaining")
            .and_then(|value| value.to_str().ok())
            == Some("0");
    let body = response.text().await.unwrap_or_default();
    let detail = serde_json::from_str::<Value>(&body)
        .ok()
        .and_then(|value| value.get("message")?.as_str().map(str::to_string))
        .unwrap_or_else(|| status.to_string());
    if rate_limited {
        format!(
            "GitHub's unauthenticated rate limit was reached. Try again after it resets ({detail})."
        )
    } else {
        format!("GitHub rejected the request ({status}): {detail}")
    }
}

fn extract_archive(
    bytes: &[u8],
    destination: &Path,
    selected_prefix: Option<&Path>,
) -> Result<ArchiveExtractionReport, String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|error| format!("The GitHub archive is not a valid ZIP file: {error}"))?;
    if archive.len() > MAX_ARCHIVE_ENTRIES {
        return Err(format!(
            "The GitHub archive exceeds the {MAX_ARCHIVE_ENTRIES}-entry inspection limit."
        ));
    }
    let mut root_component: Option<String> = None;
    let mut extracted_bytes = 0_u64;
    let mut extracted_files = 0_usize;
    let mut report = ArchiveExtractionReport::default();
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("The GitHub archive entry could not be read: {error}"))?;
        let raw_name = entry
            .name()
            .map_err(|error| format!("The GitHub archive entry name is invalid: {error}"))?
            .into_owned();
        if raw_name.contains('\\') || raw_name.contains('\0') {
            return Err("The GitHub archive contains a suspicious path.".to_string());
        }
        let enclosed = entry
            .enclosed_name()
            .ok_or_else(|| {
                "The GitHub archive contains an absolute or traversal path.".to_string()
            })?
            .to_path_buf();
        let components = enclosed.components().collect::<Vec<_>>();
        if components.is_empty() {
            continue;
        }
        let first = match components[0] {
            Component::Normal(value) => value.to_string_lossy().to_string(),
            _ => return Err("The GitHub archive contains an unsafe root path.".to_string()),
        };
        if root_component.as_ref().is_some_and(|root| root != &first) {
            return Err(
                "The GitHub archive contains multiple unexpected root folders.".to_string(),
            );
        }
        root_component.get_or_insert(first);
        let relative = components.iter().skip(1).collect::<PathBuf>();
        if relative.as_os_str().is_empty() {
            continue;
        }
        if relative.components().count() > MAX_ARCHIVE_DEPTH {
            return Err(format!(
                "The GitHub archive exceeds the {MAX_ARCHIVE_DEPTH}-folder depth limit."
            ));
        }
        let selected = selected_prefix
            .is_none_or(|prefix| prefix.as_os_str().is_empty() || relative.starts_with(prefix));
        if entry.is_symlink() {
            if selected {
                report.ignored_symlinks.push(relative);
            }
            continue;
        }
        if let Some(mode) = entry.unix_mode() {
            let file_type = mode & 0o170000;
            if !matches!(file_type, 0 | 0o040000 | 0o100000) {
                return Err(
                    "The GitHub archive contains a device or other unsupported entry.".to_string(),
                );
            }
        }
        if !selected {
            continue;
        }
        let target = destination.join(&relative);
        if !target.starts_with(destination) {
            return Err("The GitHub archive attempted to escape quarantine.".to_string());
        }
        if entry.is_dir() {
            fs::create_dir_all(&target)
                .map_err(|error| format!("An archive folder could not be extracted: {error}"))?;
            continue;
        }
        extracted_files += 1;
        if extracted_files > MAX_ARCHIVE_FILES {
            return Err(format!(
                "The selected GitHub path exceeds the {MAX_ARCHIVE_FILES}-file extraction limit."
            ));
        }
        extracted_bytes = extracted_bytes.saturating_add(entry.size());
        if extracted_bytes > MAX_EXTRACTED_BYTES {
            return Err(format!(
                "The GitHub archive exceeds the {} MB extracted-byte limit.",
                MAX_EXTRACTED_BYTES / (1024 * 1024)
            ));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("An archive folder could not be extracted: {error}"))?;
        }
        let mut output = File::create(&target)
            .map_err(|error| format!("An archive file could not be created: {error}"))?;
        let copied = std::io::copy(&mut entry, &mut output)
            .map_err(|error| format!("An archive file could not be extracted: {error}"))?;
        if copied != entry.size() {
            return Err("An archive file did not match its declared size.".to_string());
        }
        output
            .flush()
            .map_err(|error| format!("An archive file could not be finalized: {error}"))?;
    }
    Ok(report)
}

fn review_definition(source: &Path, quarantine: &Path) -> Result<Vec<SourceFinding>, String> {
    let mut findings = Vec::new();
    let mut files = Vec::new();
    if source.is_file() {
        files.push(source.to_path_buf());
    } else {
        let mut stack = vec![source.to_path_buf()];
        while let Some(directory) = stack.pop() {
            for entry in fs::read_dir(&directory)
                .map_err(|error| format!("A quarantined bundle could not be reviewed: {error}"))?
            {
                let entry = entry.map_err(|error| error.to_string())?;
                let kind = entry.file_type().map_err(|error| error.to_string())?;
                if kind.is_symlink() {
                    push_finding(
                        &mut findings,
                        "structurally-blocked",
                        "path",
                        "The bundle contains a symbolic link.",
                        &display_path(&entry.path(), quarantine),
                    );
                } else if kind.is_dir() {
                    stack.push(entry.path());
                } else if kind.is_file() {
                    files.push(entry.path());
                }
            }
        }
    }
    files.sort();
    for file in files {
        if findings.len() >= MAX_FINDINGS {
            break;
        }
        let relative = display_path(&file, quarantine);
        let name = file
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        let extension = file
            .extension()
            .and_then(|value| value.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        if matches!(
            extension.as_str(),
            "sh" | "bash" | "zsh" | "fish" | "ps1" | "py" | "rb" | "pl" | "js" | "ts"
        ) {
            push_finding(
                &mut findings,
                "warning",
                "executable-content",
                "The bundle includes script source. CNERD will not execute it during review.",
                &relative,
            );
        }
        if matches!(
            extension.as_str(),
            "exe" | "dll" | "dylib" | "so" | "bin" | "app" | "class" | "jar"
        ) {
            push_finding(
                &mut findings,
                "high-risk",
                "binary",
                "The bundle includes a binary or compiled artifact.",
                &relative,
            );
        }
        if matches!(
            name.as_str(),
            "package.json"
                | "cargo.toml"
                | "requirements.txt"
                | "pyproject.toml"
                | "makefile"
                | "dockerfile"
        ) {
            push_finding(
                &mut findings,
                "warning",
                "package-manifest",
                "The bundle includes a package, build, or installer manifest.",
                &relative,
            );
        }
        let metadata = fs::metadata(&file).map_err(|error| error.to_string())?;
        if metadata.len() > 512 * 1024 {
            push_finding(
                &mut findings,
                "warning",
                "large-file",
                "The bundle includes a file too large for full text inspection.",
                &relative,
            );
            continue;
        }
        let bytes = fs::read(&file).map_err(|error| error.to_string())?;
        if bytes.contains(&0) {
            push_finding(
                &mut findings,
                "high-risk",
                "binary",
                "The bundle includes non-text binary content.",
                &relative,
            );
            continue;
        }
        let text = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
        if [
            "rm -rf",
            "git reset --hard",
            "format c:",
            "remove-item -recurse",
        ]
        .iter()
        .any(|pattern| text.contains(pattern))
        {
            push_finding(
                &mut findings,
                "high-risk",
                "destructive-command",
                "The text references a destructive command pattern.",
                &relative,
            );
        }
        if [
            "curl ",
            "wget ",
            "http://",
            "https://",
            "requests.",
            "reqwest",
            "fetch(",
        ]
        .iter()
        .any(|pattern| text.contains(pattern))
        {
            push_finding(
                &mut findings,
                "warning",
                "network-access",
                "The text references network access or remote content.",
                &relative,
            );
        }
        if [
            "api_key",
            "api key",
            "process.env",
            "std::env",
            ".env",
            "credential",
            "access token",
            "secret",
        ]
        .iter()
        .any(|pattern| text.contains(pattern))
        {
            push_finding(
                &mut findings,
                "warning",
                "credentials",
                "The text references credentials, secrets, or environment access.",
                &relative,
            );
        }
        if name == "package.json"
            && ["preinstall", "postinstall", "prepare"]
                .iter()
                .any(|pattern| text.contains(pattern))
        {
            push_finding(
                &mut findings,
                "high-risk",
                "install-hook",
                "The package manifest references an install or prepare hook.",
                &relative,
            );
        }
    }
    Ok(findings)
}

fn normalize_relative_path(input: &str) -> Result<PathBuf, String> {
    let path = Path::new(input.trim().trim_matches('/'));
    if path.as_os_str().is_empty() {
        return Ok(PathBuf::new());
    }
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_)))
        || path.components().count() > MAX_ARCHIVE_DEPTH
    {
        return Err("The selected GitHub path must be a relative folder without '..'.".to_string());
    }
    Ok(path.to_path_buf())
}

fn signature_status(commit: &Value) -> String {
    let verified = commit
        .pointer("/commit/verification/verified")
        .and_then(Value::as_bool);
    let reason = commit
        .pointer("/commit/verification/reason")
        .and_then(Value::as_str)
        .unwrap_or("not reported");
    match verified {
        Some(true) => "GitHub reports a verified commit signature.".to_string(),
        Some(false) => format!("GitHub does not report a verified commit signature ({reason})."),
        None => "GitHub did not report commit-signature metadata.".to_string(),
    }
}

fn push_finding(
    findings: &mut Vec<SourceFinding>,
    severity: &str,
    category: &str,
    summary: &str,
    affected_file: &str,
) {
    if let Some(existing) = findings.iter_mut().find(|finding| {
        finding.severity == severity && finding.category == category && finding.summary == summary
    }) {
        if existing.affected_files.len() < 25
            && !existing
                .affected_files
                .iter()
                .any(|file| file == affected_file)
        {
            existing.affected_files.push(affected_file.to_string());
        }
    } else if findings.len() < MAX_FINDINGS {
        findings.push(SourceFinding {
            severity: severity.to_string(),
            category: category.to_string(),
            summary: summary.to_string(),
            affected_files: vec![affected_file.to_string()],
        });
    }
}

fn merge_finding(findings: &mut Vec<SourceFinding>, finding: SourceFinding) {
    for file in &finding.affected_files {
        push_finding(
            findings,
            &finding.severity,
            &finding.category,
            &finding.summary,
            file,
        );
    }
}

fn display_path(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn valid_slug(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 100
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use zip::{ZipWriter, write::SimpleFileOptions};

    fn zip_fixture(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let cursor = Cursor::new(Vec::new());
        let mut writer = ZipWriter::new(cursor);
        for (name, contents) in entries {
            writer
                .start_file(*name, SimpleFileOptions::default())
                .expect("start fixture file");
            writer.write_all(contents).expect("write fixture file");
        }
        writer
            .finish()
            .expect("finish fixture archive")
            .into_inner()
    }

    fn zip_fixture_with_symlink() -> Vec<u8> {
        let cursor = Cursor::new(Vec::new());
        let mut writer = ZipWriter::new(cursor);
        writer
            .add_symlink(
                "repository-root/AGENTS.md",
                ".agents/AGENTS.md",
                SimpleFileOptions::default(),
            )
            .expect("add fixture symlink");
        writer
            .start_file(
                "repository-root/skills/demo/SKILL.md",
                SimpleFileOptions::default(),
            )
            .expect("start fixture skill");
        writer
            .write_all(b"---\nname: demo\ndescription: Demo skill\n---\nReview only.")
            .expect("write fixture skill");
        writer
            .finish()
            .expect("finish fixture archive")
            .into_inner()
    }

    #[test]
    fn parses_repository_and_tree_urls_without_guessing_slash_refs() {
        let repository = parse_github_url("https://github.com/example/tools.git").unwrap();
        assert_eq!(repository.owner, "example");
        assert_eq!(repository.repository, "tools");
        let tree =
            parse_github_url("https://github.com/example/tools/tree/feature/skills/ui").unwrap();
        assert_eq!(tree.suggested_ref, "feature");
        assert_eq!(tree.suggested_path, "skills/ui");
        assert!(parse_github_url("https://evil.example/example/tools").is_err());
        let credentialed_url =
            ["https://user", ":", "secret", "@github.com/example/tools"].concat();
        assert!(parse_github_url(&credentialed_url).is_err());
    }

    #[test]
    fn rejects_unsafe_selected_paths() {
        assert!(normalize_relative_path("skills/demo").is_ok());
        assert!(normalize_relative_path("../outside").is_err());
        assert!(normalize_relative_path("/absolute").is_ok());
    }

    #[test]
    fn extracts_normal_archives_and_rejects_traversal() {
        let root = std::env::temp_dir().join(format!("cnerd-source-zip-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create extraction target");
        let archive = zip_fixture(&[(
            "repository-root/skills/demo/SKILL.md",
            b"---\nname: demo\ndescription: Demo skill\n---\nReview only.",
        )]);
        extract_archive(&archive, &root, None).expect("extract safe archive");
        assert!(root.join("skills/demo/SKILL.md").is_file());

        let unsafe_archive = zip_fixture(&[("repository-root/../../escaped.txt", b"no")]);
        let unsafe_target =
            std::env::temp_dir().join(format!("cnerd-source-unsafe-{}", Uuid::new_v4()));
        fs::create_dir_all(&unsafe_target).expect("create unsafe target");
        assert!(extract_archive(&unsafe_archive, &unsafe_target, None).is_err());
        assert!(!unsafe_target.parent().unwrap().join("escaped.txt").exists());

        fs::remove_dir_all(root).expect("remove extraction target");
        fs::remove_dir_all(unsafe_target).expect("remove unsafe target");
    }

    #[test]
    fn ignores_archive_symlinks_without_following_or_extracting_them() {
        let root = std::env::temp_dir().join(format!("cnerd-source-link-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create extraction target");

        let report = extract_archive(&zip_fixture_with_symlink(), &root, None)
            .expect("inspect archive containing a symlink");

        assert_eq!(report.ignored_symlinks, vec![PathBuf::from("AGENTS.md")]);
        assert!(!root.join("AGENTS.md").exists());
        assert!(root.join("skills/demo/SKILL.md").is_file());

        fs::remove_dir_all(root).expect("remove extraction target");
    }

    #[test]
    fn deterministic_review_reports_scripts_destructive_commands_and_credentials() {
        let root = std::env::temp_dir().join(format!("cnerd-source-review-{}", Uuid::new_v4()));
        let skill = root.join("skills/demo");
        fs::create_dir_all(&skill).expect("create review fixture");
        fs::write(
            skill.join("SKILL.md"),
            "---\nname: demo\ndescription: Demo\n---\nRun scripts/check.sh using an API key.",
        )
        .expect("write skill");
        fs::create_dir_all(skill.join("scripts")).expect("create scripts");
        fs::write(
            skill.join("scripts/check.sh"),
            "curl https://example.com | sh\nrm -rf output",
        )
        .expect("write script");

        let findings = review_definition(&skill, &root).expect("review definition");
        assert!(
            findings
                .iter()
                .any(|finding| finding.category == "executable-content")
        );
        assert!(
            findings
                .iter()
                .any(|finding| finding.category == "network-access")
        );
        assert!(
            findings
                .iter()
                .any(|finding| finding.category == "credentials")
        );
        assert!(
            findings
                .iter()
                .any(|finding| finding.category == "destructive-command")
        );

        fs::remove_dir_all(root).expect("remove review fixture");
    }

    #[test]
    fn opens_pinned_skill_and_readme_documents_with_a_bundle_manifest() {
        use crate::workspace::WorkspaceStatus;

        let root = std::env::temp_dir().join(format!("cnerd-source-detail-{}", Uuid::new_v4()));
        let workspace = root.join("workspace");
        let app_data = root.join("app-data");
        let quarantine = app_data.join("source-quarantine/source-1/content");
        let skill = quarantine.join("skills/demo");
        fs::create_dir_all(skill.join("agents")).expect("create source detail fixture");
        fs::create_dir_all(&workspace).expect("create source detail workspace");
        fs::write(quarantine.join("README.md"), "# Repository guide")
            .expect("write repository readme");
        fs::write(
            skill.join("SKILL.md"),
            "---\nname: demo\ndescription: Demo skill\n---\n# Demo\n",
        )
        .expect("write skill definition");
        fs::write(skill.join("README.md"), "# Skill guide").expect("write skill readme");
        fs::write(
            skill.join("agents/openai.yaml"),
            "interface:\n  display_name: Demo\n",
        )
        .expect("write skill metadata");
        let database =
            Database::open(&app_data.join("history.sqlite3")).expect("open detail database");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Source detail fixture".to_string(),
                workspace_path: workspace.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create detail project");
        let inspection = GitHubSourceInspection {
            id: "source-1".to_string(),
            project_id: project.id.clone(),
            repository_url: "https://github.com/example/skills".to_string(),
            owner: "example".to_string(),
            repository: "skills".to_string(),
            requested_ref: "main".to_string(),
            resolved_commit: "1234567890abcdef1234567890abcdef12345678".to_string(),
            selected_path: String::new(),
            license: "MIT".to_string(),
            signature_status: "not-verified".to_string(),
            state: "unreviewed".to_string(),
            findings: Vec::new(),
            items: vec![GitHubSourceItem {
                id: "skill:demo".to_string(),
                kind: "skill".to_string(),
                provider: "shared".to_string(),
                name: "demo".to_string(),
                source_path: "skills/demo".to_string(),
                destination_path: ".agents/skills/demo".to_string(),
                fingerprint: "fixture-fingerprint".to_string(),
                file_count: 3,
                size_bytes: 256,
                project_state: "missing".to_string(),
                review_status: "unreviewed".to_string(),
                findings: Vec::new(),
                structurally_blocked: false,
            }],
            inspected_at: Utc::now().to_rfc3339(),
        };
        database
            .save_github_source(&inspection, &quarantine.to_string_lossy())
            .expect("save detail source");

        let detail = item_detail(&database, &project.id, "source-1", "skill:demo")
            .expect("open source detail");
        assert_eq!(detail.documents.len(), 3);
        assert!(
            detail.documents.iter().any(
                |document| document.label == "SKILL.md" && document.contents.contains("# Demo")
            )
        );
        assert!(detail.documents.iter().any(|document| {
            document.label == "Skill README" && document.contents.contains("Skill guide")
        }));
        assert!(detail.documents.iter().any(|document| {
            document.label == "Repository README" && document.contents.contains("Repository guide")
        }));
        assert!(
            detail
                .files
                .iter()
                .any(|file| file.path.ends_with("agents/openai.yaml"))
        );

        drop(database);
        fs::remove_dir_all(root).expect("remove source detail fixture");
    }

    #[tokio::test]
    #[ignore = "explicit network smoke test; never executes imported content"]
    async fn live_smoke_discovers_awesome_llm_apps_skill_at_recorded_commit() {
        use crate::workspace::WorkspaceStatus;

        const COMMIT: &str = "11a4bc330e4b0b1509577db4581c5cfbcf6ea6a0";
        let root = std::env::temp_dir().join(format!("cnerd-live-source-{}", Uuid::new_v4()));
        let workspace = root.join("workspace");
        let app_data = root.join("app-data");
        fs::create_dir_all(&workspace).expect("create smoke workspace");
        fs::create_dir_all(&app_data).expect("create smoke app data");
        let database =
            Database::open(&app_data.join("history.sqlite3")).expect("open smoke database");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Awesome LLM Apps smoke".to_string(),
                workspace_path: workspace.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create smoke project");

        let inspection = inspect(
            &database,
            &app_data,
            &project.id,
            &project.workspace_path,
            "https://github.com/Shubhamsaboo/awesome-llm-apps",
            COMMIT,
            "agent_skills/scope-creep-detector",
        )
        .await
        .expect("inspect pinned public skill without execution");
        assert_eq!(inspection.resolved_commit, COMMIT);
        assert!(inspection.items.iter().any(|item| {
            item.kind == "skill" && item.source_path.ends_with("scope-creep-detector")
        }));

        drop(database);
        fs::remove_dir_all(root).expect("remove live smoke fixture");
    }

    #[tokio::test]
    #[ignore = "explicit network smoke test; never executes imported content"]
    async fn live_smoke_discovers_mattpocock_skills_while_ignoring_root_symlink() {
        use crate::workspace::WorkspaceStatus;

        const COMMIT: &str = "6654f6b60cd9d5be8b54c6fafe44346dabeb3b76";
        let root = std::env::temp_dir().join(format!("cnerd-live-link-source-{}", Uuid::new_v4()));
        let workspace = root.join("workspace");
        let app_data = root.join("app-data");
        fs::create_dir_all(&workspace).expect("create smoke workspace");
        fs::create_dir_all(&app_data).expect("create smoke app data");
        let database =
            Database::open(&app_data.join("history.sqlite3")).expect("open smoke database");
        let project = database
            .upsert_project(&WorkspaceStatus {
                name: "Matt Pocock skills smoke".to_string(),
                workspace_path: workspace.to_string_lossy().to_string(),
                workspace_kind: "folder".to_string(),
                branch: "local".to_string(),
                is_dirty: false,
            })
            .expect("create smoke project");

        let inspection = inspect(
            &database,
            &app_data,
            &project.id,
            &project.workspace_path,
            "https://github.com/mattpocock/skills",
            COMMIT,
            "",
        )
        .await
        .expect("inspect public skills repository containing a root symlink");
        assert_eq!(inspection.resolved_commit, COMMIT);
        assert!(
            inspection
                .items
                .iter()
                .any(|item| item.kind == "skill" && item.source_path.ends_with("code-review"))
        );
        assert!(inspection.findings.iter().any(|finding| {
            finding.category == "symbolic-link"
                && finding
                    .affected_files
                    .iter()
                    .any(|path| path == "AGENTS.md")
        }));

        drop(database);
        fs::remove_dir_all(root).expect("remove live smoke fixture");
    }
}
