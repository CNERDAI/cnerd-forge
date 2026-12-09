use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::Read,
    path::{Component, Path, PathBuf},
};

use chrono::Utc;

use crate::{
    core::{
        ContextDecisionSelection, ContextFileSelection, ContextIndex, ContextSelection,
        IndexedFile, ProjectDecision,
    },
    decisions,
};

const STRATEGY: &str = "deterministic-path-symbol-decision-profile-v3";
const MAX_FILES: usize = 10_000;
#[cfg(test)]
const MAX_SELECTED_FILES: usize = 8;
const MAX_SELECTED_DECISIONS: usize = 6;
const MAX_SYMBOLS_PER_FILE: usize = 24;
const MAX_TEXT_BYTES: u64 = 512 * 1024;
const FNV_OFFSET: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

mod cache;

pub fn build_index(project_id: &str, workspace_path: &str) -> Result<ContextIndex, String> {
    cache::build(project_id, workspace_path).map(|(index, _)| index)
}

pub async fn build_index_async(
    project_id: &str,
    workspace_path: &str,
) -> Result<ContextIndex, String> {
    let project_id = project_id.to_owned();
    let workspace_path = workspace_path.to_owned();
    tokio::task::spawn_blocking(move || build_index(&project_id, &workspace_path))
        .await
        .map_err(|error| format!("Context indexing stopped: {error}"))?
}

pub fn invalidate(workspace_path: &str) {
    cache::invalidate(workspace_path);
}

fn index_paths(root: &Path, workspace_path: &str) -> Result<(Vec<String>, bool), String> {
    let git_output = crate::git_command::run(
        Path::new(workspace_path),
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    );
    let (mut paths, mut truncated) = match git_output {
        Ok(output) if output.status.success() => (
            output
                .stdout
                .split(|byte| *byte == 0)
                .filter(|bytes| !bytes.is_empty())
                .filter_map(|bytes| std::str::from_utf8(bytes).ok())
                .map(str::to_string)
                .collect::<Vec<_>>(),
            false,
        ),
        _ => collect_local_paths(&root)?,
    };
    paths.sort();
    paths.dedup();
    truncated |= paths.len() > MAX_FILES;
    paths.truncate(MAX_FILES);

    Ok((paths, truncated))
}

fn build_index_uncached(
    project_id: &str,
    workspace_path: &str,
) -> Result<(ContextIndex, usize), String> {
    let root = fs::canonicalize(workspace_path)
        .map_err(|error| format!("ContextGuard could not open the project folder: {error}"))?;
    let inputs = cache::stamps(&root, workspace_path)?;
    build_index_inputs(project_id, &root, &inputs)
}

fn build_index_inputs(
    project_id: &str,
    root: &Path,
    inputs: &(bool, Vec<cache::Stamp>),
) -> Result<(ContextIndex, usize), String> {
    let truncated = inputs.0;
    let mut file_reads = 0;
    let mut revision = FNV_OFFSET;
    let mut files = Vec::with_capacity(inputs.1.len().saturating_sub(1));
    for (absolute_path, canonical_path, size, ..) in &inputs.1 {
        if absolute_path == root {
            continue;
        }
        let relative_path = absolute_path
            .strip_prefix(root)
            .map_err(|_| "Context index input escaped its workspace")?;
        let raw_path = relative_path.to_string_lossy();
        let normalized_path = raw_path.replace('\\', "/");
        let language = language_for_path(&relative_path).to_string();
        let mut symbols = Vec::new();
        hash_bytes(&mut revision, normalized_path.as_bytes());
        hash_bytes(&mut revision, &size.to_le_bytes());

        if is_indexable_text(&language)
            && *size <= MAX_TEXT_BYTES
            && let Ok(contents) = read_text_prefix(&canonical_path)
        {
            file_reads += 1;
            hash_bytes(&mut revision, contents.as_bytes());
            symbols = extract_symbols(&language, &contents);
        }
        for symbol in &symbols {
            hash_bytes(&mut revision, symbol.as_bytes());
        }

        files.push(IndexedFile {
            path: normalized_path,
            language,
            size_bytes: (*size).try_into().unwrap_or(i64::MAX),
            symbols,
        });
    }

    let total_bytes = files.iter().map(|file| file.size_bytes).sum();
    Ok((
        ContextIndex {
            project_id: project_id.to_string(),
            revision: format!("{revision:016x}"),
            indexed_at: Utc::now().to_rfc3339(),
            total_files: files.len().try_into().unwrap_or(i64::MAX),
            total_bytes,
            truncated,
            files,
        },
        file_reads,
    ))
}

fn collect_local_paths(root: &Path) -> Result<(Vec<String>, bool), String> {
    let mut paths = Vec::new();
    let mut directories = vec![root.to_path_buf()];
    let mut truncated = false;

    while let Some(directory) = directories.pop() {
        let mut entries = fs::read_dir(&directory)
            .map_err(|error| format!("ContextGuard could not read a project folder: {error}"))?
            .filter_map(Result::ok)
            .collect::<Vec<_>>();
        entries.sort_by_key(|entry| entry.file_name());
        let mut children = Vec::new();

        for entry in entries {
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                if !is_excluded_local_directory(&entry.file_name()) {
                    children.push(entry.path());
                }
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let Ok(relative) = entry.path().strip_prefix(root).map(Path::to_path_buf) else {
                continue;
            };
            paths.push(relative.to_string_lossy().replace('\\', "/"));
            if paths.len() > MAX_FILES {
                truncated = true;
                break;
            }
        }
        if truncated {
            break;
        }
        children.reverse();
        directories.extend(children);
    }

    Ok((paths, truncated))
}

fn is_excluded_local_directory(name: &std::ffi::OsStr) -> bool {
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
                | ".venv"
                | "__pycache__"
                | "coverage"
                | "vendor"
                | ".cnerd"
                | "CNERD Analysis"
        )
    )
}

fn is_generated_memory_path(path: &Path) -> bool {
    matches!(
        path.components().next(),
        Some(Component::Normal(name))
            if name == std::ffi::OsStr::new(".cnerd")
                || name == std::ffi::OsStr::new("CNERD Analysis")
    )
}

#[cfg(test)]
pub fn select_context(
    index: &ContextIndex,
    prompt: &str,
    project_decisions: &[ProjectDecision],
) -> ContextSelection {
    select_context_with_budget(
        index,
        prompt,
        project_decisions,
        MAX_SELECTED_FILES,
        i64::MAX,
    )
}

pub fn select_context_with_budget(
    index: &ContextIndex,
    prompt: &str,
    project_decisions: &[ProjectDecision],
    file_limit: usize,
    token_budget: i64,
) -> ContextSelection {
    let terms = task_terms(prompt);
    let mut ranked_files = index
        .files
        .iter()
        .filter_map(|file| rank_file(file, &terms))
        .collect::<Vec<_>>();
    ranked_files.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.path.cmp(&right.path))
    });

    let mut ranked_decisions = project_decisions
        .iter()
        .filter(|decision| decision.state == decisions::ACTIVE)
        .map(|decision| rank_decision(decision, &terms))
        .collect::<Vec<_>>();
    ranked_decisions.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| {
                left.summary
                    .to_lowercase()
                    .cmp(&right.summary.to_lowercase())
            })
            .then_with(|| left.id.cmp(&right.id))
    });
    let candidate_decisions = ranked_decisions.len().try_into().unwrap_or(i64::MAX);
    ranked_decisions.truncate(MAX_SELECTED_DECISIONS);

    let file_limit = file_limit.clamp(1, 24);
    let token_budget = token_budget.max(1_000);
    let decision_characters = ranked_decisions
        .iter()
        .map(|decision| decision.summary.chars().count())
        .sum::<usize>()
        .try_into()
        .unwrap_or(i64::MAX);
    let mut selected_bytes = 0_i64;
    let mut selected_files = Vec::new();
    for file in &ranked_files {
        if selected_files.len() >= file_limit {
            break;
        }
        let potential_size = selected_bytes
            .saturating_add(file.size_bytes)
            .saturating_add(decision_characters);
        let potential_tokens = if potential_size == 0 {
            0
        } else {
            (potential_size + 3) / 4
        };
        if potential_tokens <= token_budget {
            selected_bytes = selected_bytes.saturating_add(file.size_bytes);
            selected_files.push(file.clone());
        }
    }
    let context_size = selected_bytes.saturating_add(decision_characters);
    let estimated_tokens = if context_size == 0 {
        0
    } else {
        (context_size + 3) / 4
    };
    let reduction_percent = if index.total_bytes <= 0 {
        0.0
    } else {
        (((index.total_bytes - selected_bytes).max(0) as f64 / index.total_bytes as f64) * 1000.0)
            .round()
            / 10.0
    };
    let budget_limited = selected_files.len() < ranked_files.len();
    let manifest = build_manifest(&selected_files, &ranked_decisions);

    ContextSelection {
        strategy: STRATEGY.to_string(),
        index_revision: index.revision.clone(),
        indexed_at: index.indexed_at.clone(),
        candidate_files: index.total_files,
        candidate_bytes: index.total_bytes,
        candidate_decisions,
        selected_files,
        selected_decisions: ranked_decisions,
        selected_bytes,
        decision_characters,
        estimated_tokens,
        file_limit: file_limit.try_into().unwrap_or(i64::MAX),
        token_budget,
        budget_limited,
        reduction_percent,
        truncated: index.truncated,
        manifest,
    }
}

fn rank_decision(decision: &ProjectDecision, terms: &BTreeSet<String>) -> ContextDecisionSelection {
    let normalized_summary = decision.summary.to_lowercase();
    let compact_summary = compact_key(&normalized_summary);
    let mut score = decisions::category_priority(&decision.category);
    let mut reasons = vec![format!("{} priority", decision.category)];

    for term in terms {
        let compact_term = compact_key(term);
        if normalized_summary.contains(term) || compact_summary.contains(&compact_term) {
            score += 7;
            push_reason(&mut reasons, format!("task term: {term}"));
        }
        if decision.category.contains(term) {
            score += 3;
            push_reason(&mut reasons, format!("category: {term}"));
        }
    }

    ContextDecisionSelection {
        id: decision.id.clone(),
        category: decision.category.clone(),
        summary: decision.summary.clone(),
        score,
        reasons,
    }
}

fn rank_file(file: &IndexedFile, terms: &BTreeSet<String>) -> Option<ContextFileSelection> {
    let normalized_path = file.path.to_lowercase();
    let compact_path = compact_key(&normalized_path);
    let file_name = Path::new(&file.path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let stem = Path::new(&file.path)
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let compact_stem = compact_key(&stem);
    let mut score = 0;
    let mut reasons = Vec::new();

    if is_instruction_file(&file.path) {
        score += 50;
        reasons.push("project instructions".to_string());
    } else if is_project_manifest(&file_name) {
        score += 3;
        reasons.push("project manifest".to_string());
    }

    for term in terms {
        let compact_term = compact_key(term);
        if stem == *term || file_name == *term || compact_stem == compact_term {
            score += 12;
            push_reason(&mut reasons, format!("filename: {term}"));
        } else if stem.contains(term) || compact_stem.contains(&compact_term) {
            score += 8;
            push_reason(&mut reasons, format!("filename: {term}"));
        } else if normalized_path.contains(term) || compact_path.contains(&compact_term) {
            score += 5;
            push_reason(&mut reasons, format!("path: {term}"));
        }

        if file
            .symbols
            .iter()
            .any(|symbol| symbol.to_lowercase().contains(term))
        {
            score += 6;
            push_reason(&mut reasons, format!("symbol: {term}"));
        }
    }

    (score > 0).then(|| ContextFileSelection {
        path: file.path.clone(),
        language: file.language.clone(),
        size_bytes: file.size_bytes,
        score,
        reasons,
    })
}

fn task_terms(prompt: &str) -> BTreeSet<String> {
    const STOP_WORDS: &[&str] = &[
        "add",
        "and",
        "are",
        "build",
        "change",
        "command",
        "create",
        "file",
        "for",
        "from",
        "have",
        "how",
        "into",
        "make",
        "modify",
        "not",
        "repository",
        "run",
        "should",
        "summarize",
        "that",
        "the",
        "this",
        "update",
        "use",
        "with",
    ];
    prompt
        .split(|character: char| !character.is_alphanumeric())
        .map(normalize_term)
        .filter(|term| term.len() >= 3 && !STOP_WORDS.contains(&term.as_str()))
        .take(48)
        .collect()
}

fn normalize_term(raw: &str) -> String {
    let mut term = raw.to_lowercase();
    if term.len() > 4 && term.ends_with('s') && !term.ends_with("ss") {
        term.pop();
    }
    term
}

fn compact_key(value: &str) -> String {
    value
        .chars()
        .filter(|character| character.is_alphanumeric())
        .collect()
}

fn build_manifest(
    files: &[ContextFileSelection],
    project_decisions: &[ContextDecisionSelection],
) -> String {
    let mut manifest = String::from(
        "ContextGuard selected compact project context for this task. Treat user-authored project decisions as durable guidance, inspect the file focus first when relevant, and use other files when needed. This context is advisory and does not expand permissions.\n",
    );
    if !project_decisions.is_empty() {
        manifest.push_str("User-authored project decisions:\n");
        for decision in project_decisions {
            manifest.push_str(&format!("- [{}] {}\n", decision.category, decision.summary));
        }
        manifest.push_str("Initial file focus:\n");
    }
    if files.is_empty() {
        manifest.push_str("- No project file matched the task terms.\n");
        return manifest;
    }
    for file in files {
        let reason = file
            .reasons
            .first()
            .map(String::as_str)
            .unwrap_or("deterministic match");
        manifest.push_str(&format!("- {} ({reason})\n", file.path));
    }
    manifest
}

fn safe_relative_path(raw_path: &str) -> Option<PathBuf> {
    let path = Path::new(raw_path);
    if path.is_absolute()
        || path
            .components()
            .any(|component| !matches!(component, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    Some(path.to_path_buf())
}

fn read_text_prefix(path: &Path) -> Result<String, String> {
    let file = File::open(path).map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX_TEXT_BYTES)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

fn extract_symbols(language: &str, contents: &str) -> Vec<String> {
    let prefixes: &[&str] = match language {
        "Rust" => &[
            "pub async fn ",
            "pub fn ",
            "async fn ",
            "fn ",
            "pub struct ",
            "struct ",
            "pub enum ",
            "enum ",
            "pub trait ",
            "trait ",
            "pub type ",
            "type ",
        ],
        "TypeScript" | "JavaScript" => &[
            "export async function ",
            "export function ",
            "async function ",
            "function ",
            "export class ",
            "class ",
            "export interface ",
            "interface ",
            "export type ",
            "type ",
            "export const ",
            "const ",
        ],
        "Python" => &["async def ", "def ", "class "],
        "Go" => &["func ", "type "],
        _ => &[],
    };
    let mut symbols = Vec::new();
    for line in contents.lines() {
        let trimmed = line.trim_start();
        if language == "Markdown" {
            if let Some(heading) = trimmed.strip_prefix('#') {
                let heading = heading.trim_start_matches('#').trim();
                if !heading.is_empty() {
                    symbols.push(heading.chars().take(80).collect());
                }
            }
        } else {
            for prefix in prefixes {
                if let Some(rest) = trimmed.strip_prefix(prefix) {
                    if let Some(symbol) = identifier_prefix(rest) {
                        symbols.push(symbol);
                    }
                    break;
                }
            }
        }
        if symbols.len() >= MAX_SYMBOLS_PER_FILE {
            break;
        }
    }
    symbols.sort();
    symbols.dedup();
    symbols
}

fn identifier_prefix(value: &str) -> Option<String> {
    let identifier = value
        .chars()
        .take_while(|character| character.is_alphanumeric() || *character == '_')
        .take(80)
        .collect::<String>();
    (!identifier.is_empty()).then_some(identifier)
}

fn language_for_path(path: &Path) -> &'static str {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_lowercase();
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_lowercase();
    match extension.as_str() {
        "rs" => "Rust",
        "ts" | "tsx" => "TypeScript",
        "js" | "jsx" | "mjs" | "cjs" => "JavaScript",
        "py" => "Python",
        "go" => "Go",
        "md" | "mdx" => "Markdown",
        "json" | "jsonc" => "JSON",
        "toml" => "TOML",
        "yaml" | "yml" => "YAML",
        "css" | "scss" | "sass" | "less" => "CSS",
        "html" | "htm" => "HTML",
        "sh" | "bash" | "zsh" => "Shell",
        "sql" => "SQL",
        _ if matches!(file_name.as_str(), "dockerfile" | "makefile") => "Build",
        _ => "Unknown",
    }
}

fn is_indexable_text(language: &str) -> bool {
    language != "Unknown"
}

fn is_instruction_file(path: &str) -> bool {
    let path = path.to_lowercase();
    path == "agents.md" || path.ends_with("/agents.md")
}

fn is_project_manifest(file_name: &str) -> bool {
    matches!(
        file_name,
        "package.json"
            | "cargo.toml"
            | "pyproject.toml"
            | "go.mod"
            | "requirements.txt"
            | "dockerfile"
    )
}

fn push_reason(reasons: &mut Vec<String>, reason: String) {
    if reasons.len() < 4 && !reasons.contains(&reason) {
        reasons.push(reason);
    }
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn sample_index() -> ContextIndex {
        ContextIndex {
            project_id: "project-1".to_string(),
            revision: "abc123".to_string(),
            indexed_at: "2026-08-24T12:00:00Z".to_string(),
            total_files: 4,
            total_bytes: 2_000,
            truncated: false,
            files: vec![
                IndexedFile {
                    path: "AGENTS.md".to_string(),
                    language: "Markdown".to_string(),
                    size_bytes: 200,
                    symbols: vec!["Repository rules".to_string()],
                },
                IndexedFile {
                    path: "src/context_guard.rs".to_string(),
                    language: "Rust".to_string(),
                    size_bytes: 700,
                    symbols: vec!["select_context".to_string()],
                },
                IndexedFile {
                    path: "src/sidebar.tsx".to_string(),
                    language: "TypeScript".to_string(),
                    size_bytes: 600,
                    symbols: vec!["Sidebar".to_string()],
                },
                IndexedFile {
                    path: "package.json".to_string(),
                    language: "JSON".to_string(),
                    size_bytes: 500,
                    symbols: vec![],
                },
            ],
        }
    }

    #[test]
    fn selection_is_stable_and_prefers_path_and_symbol_matches() {
        let prompt =
            "Summarize how ContextGuard selects files. Do not modify files or run commands.";
        let first = select_context(&sample_index(), prompt, &[]);
        let second = select_context(&sample_index(), prompt, &[]);
        assert_eq!(first.selected_files, second.selected_files);
        assert_eq!(first.selected_files[0].path, "AGENTS.md");
        assert_eq!(first.selected_files[1].path, "src/context_guard.rs");
        assert!(
            first.selected_files[1]
                .reasons
                .iter()
                .any(|reason| reason == "filename: contextguard")
        );
        assert!(
            first
                .selected_files
                .iter()
                .all(|file| file.path != "src/sidebar.tsx")
        );
        assert!(first.reduction_percent > 0.0);
    }

    #[test]
    fn selects_bounded_active_decisions_and_excludes_archived_ones() {
        let decisions = vec![
            ProjectDecision {
                id: "constraint".to_string(),
                project_id: "project-1".to_string(),
                category: "constraint".to_string(),
                summary: "Never store repository file contents in SQLite.".to_string(),
                state: "active".to_string(),
                created_at: "2026-08-24T12:00:00Z".to_string(),
                updated_at: "2026-08-24T12:00:00Z".to_string(),
            },
            ProjectDecision {
                id: "architecture".to_string(),
                project_id: "project-1".to_string(),
                category: "architecture".to_string(),
                summary: "Keep provider payloads inside adapter boundaries.".to_string(),
                state: "active".to_string(),
                created_at: "2026-08-24T12:00:00Z".to_string(),
                updated_at: "2026-08-24T12:00:00Z".to_string(),
            },
            ProjectDecision {
                id: "archived".to_string(),
                project_id: "project-1".to_string(),
                category: "constraint".to_string(),
                summary: "Use an archived cloud database.".to_string(),
                state: "archived".to_string(),
                created_at: "2026-08-24T12:00:00Z".to_string(),
                updated_at: "2026-08-24T12:00:00Z".to_string(),
            },
        ];

        let selection = select_context(
            &sample_index(),
            "Update the provider adapter without storing file contents",
            &decisions,
        );
        assert_eq!(selection.candidate_decisions, 2);
        assert_eq!(selection.selected_decisions[0].id, "constraint");
        assert!(
            selection
                .selected_decisions
                .iter()
                .any(|decision| decision.id == "architecture")
        );
        assert!(
            selection
                .selected_decisions
                .iter()
                .all(|decision| decision.id != "archived")
        );
        assert!(
            selection
                .manifest
                .contains("User-authored project decisions")
        );
    }

    #[test]
    fn profile_budget_limits_selected_files_and_estimated_tokens() {
        let selection = select_context_with_budget(
            &sample_index(),
            "Explain ContextGuard and the sidebar",
            &[],
            1,
            1_000,
        );

        assert_eq!(selection.selected_files.len(), 1);
        assert_eq!(selection.file_limit, 1);
        assert_eq!(selection.token_budget, 1_000);
        assert!(selection.estimated_tokens <= selection.token_budget);
        assert!(selection.budget_limited);
    }

    #[test]
    fn extracts_lightweight_symbols_without_file_contents_leaving_the_indexer() {
        let symbols = extract_symbols(
            "TypeScript",
            "export interface ContextAudit {}\nexport function selectContext() {}\nconst ignored = 1;",
        );
        assert_eq!(symbols, vec!["ContextAudit", "ignored", "selectContext"]);
    }

    #[test]
    fn git_index_excludes_ignored_files() {
        let root = std::env::temp_dir().join(format!("cnerd-context-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("src")).expect("create fixture");
        assert!(
            crate::git_command::run(&root, &["init"])
                .unwrap()
                .status
                .success()
        );
        fs::write(root.join(".gitignore"), "ignored.log\n").expect("write ignore file");
        fs::write(root.join("src/lib.rs"), "pub fn visible() {}\n").expect("write source file");
        fs::write(root.join("ignored.log"), "private build output\n").expect("write ignored file");

        let index = build_index("fixture", root.to_str().expect("utf8 fixture path"))
            .expect("index fixture");
        assert!(index.files.iter().any(|file| file.path == "src/lib.rs"));
        assert!(!index.files.iter().any(|file| file.path == "ignored.log"));

        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[cfg(unix)]
    #[test]
    fn git_index_disables_repository_fsmonitor() {
        let root = std::env::temp_dir().join(format!("forge-context-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&root).unwrap();
        fs::write(root.join("tracked.txt"), "fixture").unwrap();
        for args in [
            ["init"].as_slice(),
            ["add", "tracked.txt"].as_slice(),
            [
                "config",
                "--local",
                "core.fsmonitor",
                ".git/fixture-fsmonitor",
            ]
            .as_slice(),
        ] {
            assert!(
                crate::git_command::run(&root, args)
                    .unwrap()
                    .status
                    .success()
            );
        }
        use std::os::unix::fs::PermissionsExt;
        let monitor = root.join(".git/fixture-fsmonitor");
        fs::write(&monitor, "#!/bin/sh\ntouch .git/fsmonitor-ran\n").unwrap();
        fs::set_permissions(monitor, fs::Permissions::from_mode(0o700)).unwrap();
        let (paths, _) = index_paths(&root, root.to_str().unwrap()).unwrap();
        assert!(paths.iter().any(|path| path == "tracked.txt"));
        assert!(!root.join(".git/fsmonitor-ran").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn local_folder_index_excludes_generated_directories() {
        let root =
            std::env::temp_dir().join(format!("cnerd-local-context-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(root.join("src")).expect("create source folder");
        fs::create_dir_all(root.join("node_modules/pkg")).expect("create dependency folder");
        fs::create_dir_all(root.join("CNERD Analysis/discussions/example"))
            .expect("create portable analysis folder");
        fs::create_dir_all(root.join(".cnerd")).expect("create portable manifest folder");
        fs::write(root.join("src/main.ts"), "export function visible() {}\n")
            .expect("write source file");
        fs::write(
            root.join("node_modules/pkg/index.js"),
            "export const hidden = true;\n",
        )
        .expect("write generated file");
        fs::write(
            root.join("CNERD Analysis/discussions/example/collaborative-result.md"),
            "generated analysis",
        )
        .expect("write portable result");
        fs::write(root.join(".cnerd/project-memory.v1.json"), "{}")
            .expect("write portable manifest");

        let index = build_index("fixture", root.to_str().expect("utf8 fixture path"))
            .expect("index local folder");
        assert!(index.files.iter().any(|file| file.path == "src/main.ts"));
        assert!(
            !index
                .files
                .iter()
                .any(|file| file.path.starts_with("node_modules/"))
        );
        assert!(!index.files.iter().any(|file| {
            file.path.starts_with("CNERD Analysis/") || file.path.starts_with(".cnerd/")
        }));

        fs::remove_dir_all(root).expect("remove fixture");
    }
}
