//! Unified skill and plugin inventory.
//!
//! This module is intentionally the only place where the Skills UI talks to the
//! Codex app-server.  Keeping the protocol parsing here prevents the startup
//! inventory and the settings inventory from drifting apart.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    process::Stdio,
};

use chrono::Utc;
use serde_json::{Value, json};
use tauri::{AppHandle, Manager, State};
use tokio::{
    io::{AsyncBufReadExt, BufReader, Lines},
    process::{Child, ChildStdout},
};

use crate::{
    AppState, bundled_skills, codex_adapter,
    core::{
        PluginAppSummary, PluginCatalogItem, PluginDetail, PluginHookSummary, PluginInstallResult,
        PluginSearchPage, PluginSkillSummary, SkillCatalogIssue, SkillInventory,
        SkillInventoryItem, SkillLocation,
    },
    skill_library,
};

const MAX_PREVIEW_BYTES: usize = 16 * 1024;

struct Client {
    child: Child,
    stdin: tokio::process::ChildStdin,
    lines: Lines<BufReader<ChildStdout>>,
    request_id: u64,
}

impl Client {
    async fn start(workspace: &Path) -> Result<Self, String> {
        let launch = codex_adapter::resolve_codex_launch()?;
        // Shared launcher: npm-shim handling, own process group, no console window.
        let mut child = crate::provider_executables::command(&launch.executable)?
            .args(["app-server", "--listen", "stdio://"])
            .current_dir(workspace)
            .env("PATH", &launch.path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| format!("Codex app-server could not start: {error}"))?;
        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "Codex app-server did not expose input.".to_string())?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "Codex app-server did not expose output.".to_string())?;
        let mut client = Self {
            child,
            stdin,
            lines: BufReader::new(stdout).lines(),
            request_id: 1,
        };
        client.call("initialize", json!({
            "clientInfo": { "name": "cnerd_agent_center", "title": "CNerd Forge", "version": env!("CARGO_PKG_VERSION") }
        })).await?;
        codex_adapter::send_json(
            &mut client.stdin,
            &json!({ "method": "initialized", "params": {} }),
        )
        .await?;
        Ok(client)
    }

    async fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.request_id;
        self.request_id += 1;
        codex_adapter::send_json(
            &mut self.stdin,
            &json!({ "method": method, "id": id, "params": params }),
        )
        .await?;
        let (response, _) = codex_adapter::wait_for_response(&mut self.lines, id).await?;
        Ok(response.get("result").cloned().unwrap_or(Value::Null))
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // Stop the app-server and anything it started, not only the direct child.
        let _ = crate::provider_executables::kill_tree(&mut self.child);
    }
}

fn issue(
    source: impl Into<String>,
    severity: &str,
    message: impl Into<String>,
    path: Option<String>,
) -> SkillCatalogIssue {
    SkillCatalogIssue {
        source: source.into(),
        severity: severity.to_string(),
        message: message.into(),
        path,
    }
}

pub fn normalize_skill_name(value: &str) -> String {
    let normalized = value
        .split(|character: char| character == '-' || character == '_' || character.is_whitespace())
        .filter(|part| !part.is_empty())
        .map(|part| part.to_lowercase())
        .collect::<Vec<_>>()
        .join(" ");
    if normalized == "operation integrity" {
        "operational integrity".to_string()
    } else {
        normalized
    }
}

fn searchable(value: &str) -> String {
    normalize_skill_name(value)
}

fn source_id(path: &Path) -> String {
    std::fs::canonicalize(path)
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .to_string()
}

fn string_at(value: &Value, pointers: &[&str]) -> String {
    pointers
        .iter()
        .find_map(|pointer| value.pointer(pointer).and_then(Value::as_str))
        .unwrap_or_default()
        .to_string()
}

fn bool_at(value: &Value, pointers: &[&str], fallback: bool) -> bool {
    pointers
        .iter()
        .find_map(|pointer| value.pointer(pointer).and_then(Value::as_bool))
        .unwrap_or(fallback)
}

fn strings_at(value: &Value, pointers: &[&str]) -> Vec<String> {
    pointers
        .iter()
        .find_map(|pointer| {
            value
                .pointer(pointer)
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.as_str().map(str::to_string))
                        .collect()
                })
        })
        .unwrap_or_default()
}

fn plugin_from_summary(summary: &Value, installed: bool) -> PluginCatalogItem {
    let name = string_at(summary, &["/name", "/id"]);
    PluginCatalogItem {
        id: string_at(summary, &["/id", "/name"]),
        name: name.clone(),
        display_name: string_at(
            summary,
            &["/interface/displayName", "/displayName", "/name"],
        ),
        description: string_at(summary, &["/interface/longDescription", "/description"]),
        short_description: string_at(
            summary,
            &[
                "/interface/shortDescription",
                "/shortDescription",
                "/description",
            ],
        ),
        publisher: Some(string_at(
            summary,
            &["/publisher/name", "/publisher", "/developer/name"],
        ))
        .filter(|s| !s.is_empty()),
        category: Some(string_at(summary, &["/interface/category", "/category"]))
            .filter(|s| !s.is_empty()),
        capabilities: strings_at(summary, &["/interface/capabilities", "/capabilities"]),
        version: Some(string_at(summary, &["/version", "/localVersion"])).filter(|s| !s.is_empty()),
        installed: installed || bool_at(summary, &["/installed"], false),
        enabled: bool_at(summary, &["/enabled"], true),
        availability: string_at(summary, &["/availability", "/scope"]).if_empty("available"),
        disabled_reason: Some(string_at(summary, &["/disabledReason"])).filter(|s| !s.is_empty()),
        marketplace_name: Some(string_at(
            summary,
            &["/marketplaceName", "/marketplace/name"],
        ))
        .filter(|s| !s.is_empty()),
        marketplace_path: Some(string_at(
            summary,
            &["/marketplacePath", "/marketplace/path"],
        ))
        .filter(|s| !s.is_empty()),
        keywords: strings_at(summary, &["/keywords"]),
        auth_policy: Some(string_at(summary, &["/authPolicy"])).filter(|s| !s.is_empty()),
    }
}

trait StringExt {
    fn if_empty(self, fallback: &str) -> String;
}
impl StringExt for String {
    fn if_empty(self, fallback: &str) -> String {
        if self.is_empty() {
            fallback.to_string()
        } else {
            self
        }
    }
}

fn skill_from_app_server(
    value: &Value,
    core_root: &Path,
) -> Option<(String, SkillLocation, String, String)> {
    let name = string_at(value, &["/name"]);
    if name.is_empty() {
        return None;
    }
    let path = Some(string_at(value, &["/path"])).filter(|s| !s.is_empty());
    let scope_raw = string_at(value, &["/scope"]);
    let scope = match scope_raw.as_str() {
        "repo" => "project".to_string(),
        "user" | "system" | "admin" => "personal".to_string(),
        other if !other.is_empty() => other.to_string(),
        _ => "personal".to_string(),
    };
    let canonical_core_root =
        std::fs::canonicalize(core_root).unwrap_or_else(|_| core_root.to_path_buf());
    let origin = if path.as_deref().is_some_and(|path| {
        std::fs::canonicalize(path)
            .unwrap_or_else(|_| PathBuf::from(path))
            .starts_with(&canonical_core_root)
    }) {
        "cnerd-core"
    } else {
        "codex"
    };
    let fingerprint = path.as_deref().and_then(|path| {
        skill_library::skill_bundle_fingerprint(Path::new(path))
            .ok()
            .map(|(fingerprint, _, _)| fingerprint)
    });
    let location = SkillLocation {
        updated_at: None,
        file_modified_at: None,
        id: path
            .as_deref()
            .map(|path| source_id(Path::new(path)))
            .unwrap_or_else(|| format!("codex:{name}")),
        scope: scope.clone(),
        origin: origin.to_string(),
        provider: "codex".to_string(),
        path,
        plugin_id: None,
        plugin_name: None,
        enabled: bool_at(value, &["/enabled"], true),
        editable: origin != "cnerd-core",
        fingerprint,
        version: None,
    };
    Some((
        name,
        location,
        string_at(value, &["/interface/displayName", "/name"]),
        string_at(value, &["/description", "/interface/shortDescription"]),
    ))
}

fn preview(path: &Path) -> Option<(String, bool)> {
    let bytes = std::fs::read(if path.is_dir() {
        path.join("SKILL.md")
    } else {
        path.to_path_buf()
    })
    .ok()?;
    let truncated = bytes.len() > MAX_PREVIEW_BYTES;
    let end = bytes.len().min(MAX_PREVIEW_BYTES);
    Some((
        String::from_utf8_lossy(&bytes[..end]).to_string(),
        truncated,
    ))
}

fn merge_item(
    groups: &mut BTreeMap<String, SkillInventoryItem>,
    key: String,
    name: String,
    display_name: String,
    description: String,
    location: SkillLocation,
    version: Option<String>,
    content: Option<(String, bool)>,
) {
    let item = groups
        .entry(key.clone())
        .or_insert_with(|| SkillInventoryItem {
            id: key.clone(),
            name: name.clone(),
            display_name: if display_name.is_empty() {
                name.clone()
            } else {
                display_name.clone()
            },
            description: description.clone(),
            status: "library".to_string(),
            providers: Vec::new(),
            version: version.clone(),
            conflict_state: "none".to_string(),
            locations: Vec::new(),
            content_preview: content.as_ref().map(|pair| pair.0.clone()),
            preview_truncated: content.as_ref().is_some_and(|pair| pair.1),
        });
    if item.description.is_empty() && !description.is_empty() {
        item.description = description;
    }
    if item.display_name == item.name && !display_name.is_empty() {
        item.display_name = display_name;
    }
    if item.version.is_none() {
        item.version = version;
    }
    if location.provider == "shared" {
        for provider in ["codex", "claude"] {
            if !item.providers.iter().any(|current| current == provider) {
                item.providers.push(provider.to_string());
            }
        }
    } else if !item.providers.contains(&location.provider) {
        item.providers.push(location.provider.clone());
    }
    if item.content_preview.is_none() {
        item.content_preview = content.as_ref().map(|pair| pair.0.clone());
        item.preview_truncated = content.as_ref().is_some_and(|pair| pair.1);
    }
    if let Some(existing) = item
        .locations
        .iter_mut()
        .find(|existing| existing.id == location.id)
    {
        existing.enabled |= location.enabled;
        existing.editable |= location.editable;
        if existing.origin == "cnerd-library" && location.origin != "cnerd-library" {
            existing.scope = location.scope;
            existing.origin = location.origin;
            existing.provider = location.provider;
            existing.plugin_id = location.plugin_id;
            existing.plugin_name = location.plugin_name;
            existing.version = location.version;
        }
        if existing.fingerprint.is_none() {
            existing.fingerprint = location.fingerprint;
        }
    } else {
        item.locations.push(location);
    }
    let fingerprints = item
        .locations
        .iter()
        .filter_map(|entry| entry.fingerprint.as_deref())
        .collect::<BTreeSet<_>>();
    item.conflict_state = if fingerprints.len() > 1 {
        "different-content"
    } else if item.locations.len() > 1
        && fingerprints.len() == 1
        && item
            .locations
            .iter()
            .all(|entry| entry.fingerprint.is_some())
    {
        "identical-copies"
    } else if item.locations.len() > 1 {
        "unknown-equivalence"
    } else {
        "none"
    }
    .to_string();
    // Saved library alternatives are not competing runtime definitions. Keep their
    // fingerprints visible for explicit copy selection, but assess availability
    // using only enabled runtime locations.
    let active_locations = item
        .locations
        .iter()
        .filter(|entry| {
            entry.enabled
                && (entry.origin == "cnerd-core"
                    || entry.origin == "codex"
                    || entry.origin == "plugin"
                    || entry.scope == "project"
                    || entry.scope == "core")
        })
        .collect::<Vec<_>>();
    let has_available_location = !active_locations.is_empty();
    let active_fingerprints = active_locations
        .iter()
        .filter_map(|entry| entry.fingerprint.as_deref())
        .collect::<BTreeSet<_>>();
    let active_conflict = active_locations.len() > 1
        && (active_fingerprints.len() != 1
            || active_locations
                .iter()
                .any(|entry| entry.fingerprint.is_none()));
    let has_runtime_location = item.locations.iter().any(|entry| {
        entry.origin == "cnerd-core"
            || entry.origin == "codex"
            || entry.origin == "plugin"
            || entry.scope == "project"
            || entry.scope == "core"
    });
    item.status = if active_conflict
        || (!has_available_location
            && matches!(
                item.conflict_state.as_str(),
                "different-content" | "unknown-equivalence"
            )) {
        "needs-attention"
    } else if has_available_location {
        "available"
    } else if has_runtime_location {
        "disabled"
    } else {
        "library"
    }
    .to_string();
}

async fn build_inventory(
    app: &AppHandle,
    project_id: &str,
    force_reload: bool,
    state: &AppState,
) -> Result<SkillInventory, String> {
    let project = state.db.get_project(project_id)?;
    let app_data =
        crate::native_paths::app_data_dir(app.app_handle()).map_err(|error| error.to_string())?;
    let core_root = bundled_skills::core_root(app, &app_data)?;
    let mut groups = BTreeMap::new();
    let mut issues = Vec::new();
    let mut truncated = false;
    for entry in bundled_skills::skill_catalog(app)?
        .into_iter()
        .filter(|entry| entry.core)
    {
        let path = PathBuf::from(&entry.source_path);
        let location = SkillLocation {
            updated_at: None,
            file_modified_at: None,
            id: source_id(&path),
            scope: "core".to_string(),
            origin: "cnerd-core".to_string(),
            provider: "shared".to_string(),
            path: Some(entry.source_path.clone()),
            plugin_id: None,
            plugin_name: None,
            enabled: true,
            editable: false,
            fingerprint: Some(entry.fingerprint.clone()),
            version: Some(entry.version.clone()),
        };
        merge_item(
            &mut groups,
            normalize_skill_name(&entry.name),
            entry.name,
            entry.display_name,
            entry.description,
            location,
            Some(entry.version),
            preview(&path),
        );
    }
    let home = crate::native_paths::home_dir(app.app_handle())
        .map_err(|error| format!("Could not find the local home folder: {error}"))?;
    let managed_root = skill_library::managed_global_root(&app_data)?;
    let roots = skill_library::complete_skill_scan_roots(
        state.db.skill_library_roots()?,
        &home,
        &managed_root,
    );
    if !roots.is_empty() {
        match skill_library::scan(project_id, &project.workspace_path, &roots) {
            Ok(library) => {
                let library_truncated = library.truncated;
                truncated |= library_truncated;
                for warning in library.warnings {
                    issues.push(issue("library", "warning", warning, None));
                }
                for item in library
                    .items
                    .into_iter()
                    .filter(|item| item.kind == "skill")
                {
                    let locations = if item.source_locations.is_empty() {
                        vec![crate::core::LibrarySourceLocation {
                            path: item.source_path.clone(),
                            scope: item.scope.clone(),
                        }]
                    } else {
                        item.source_locations.clone()
                    };
                    for source in locations {
                        let location = SkillLocation {
                            updated_at: None,
                            file_modified_at: None,
                            id: source_id(Path::new(&source.path)),
                            scope: source.scope,
                            origin: "cnerd-library".to_string(),
                            provider: item.provider.clone(),
                            path: Some(source.path.clone()),
                            plugin_id: None,
                            plugin_name: None,
                            enabled: false,
                            editable: source.path.contains("global-library"),
                            fingerprint: Some(item.fingerprint.clone()),
                            version: None,
                        };
                        merge_item(
                            &mut groups,
                            normalize_skill_name(&item.name),
                            item.name.clone(),
                            String::new(),
                            item.description.clone(),
                            location,
                            None,
                            (source.path == item.source_path)
                                .then(|| (item.content_preview.clone(), item.preview_truncated)),
                        );
                    }
                }
                if library_truncated {
                    issues.push(issue(
                        "library",
                        "warning",
                        "The skill library scan reached its safety limit; counts may be incomplete.",
                        None,
                    ));
                }
            }
            Err(error) => issues.push(issue("library", "warning", error, None)),
        }
    }
    match Client::start(Path::new(&project.workspace_path)).await {
        Ok(mut client) => {
            let _ = client
                .call(
                    "skills/extraRoots/set",
                    json!({ "extraRoots": [core_root.to_string_lossy()] }),
                )
                .await;
            match client
                .call(
                    "skills/list",
                    json!({ "cwds": [project.workspace_path], "forceReload": force_reload }),
                )
                .await
            {
                Ok(result) => {
                    for value in result
                        .pointer("/skills")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                    {
                        if let Some((name, location, display, description)) =
                            skill_from_app_server(value, &core_root)
                        {
                            merge_item(
                                &mut groups,
                                normalize_skill_name(&name),
                                name,
                                display,
                                description,
                                location,
                                None,
                                None,
                            );
                        }
                    }
                    if let Some(errors) = result.pointer("/errors").and_then(Value::as_array) {
                        for error in errors {
                            issues.push(issue("skills/list", "warning", error.to_string(), None));
                        }
                    }
                }
                Err(error) => issues.push(issue("skills/list", "warning", error, None)),
            }
            if let Ok(installed) = client.call("plugin/installed", json!({})).await {
                let plugins = installed
                    .pointer("plugins")
                    .and_then(Value::as_array)
                    .or_else(|| installed.as_array())
                    .cloned()
                    .unwrap_or_default();
                for plugin in plugins {
                    let summary = plugin_from_summary(&plugin, true);
                    if let Ok(detail) = client.call("plugin/read", json!({ "pluginName": summary.name, "remoteMarketplaceName": summary.marketplace_name, "marketplacePath": summary.marketplace_path })).await {
                        for skill in detail.pointer("skills").and_then(Value::as_array).into_iter().flatten() {
                            let name = string_at(skill, &["/name"]); if name.is_empty() { continue; }
                            let path = Some(string_at(skill, &["/path"])).filter(|s| !s.is_empty());
                            let location = SkillLocation { updated_at: None, file_modified_at: None, id: path.as_deref().map(|path| source_id(Path::new(path))).unwrap_or_else(|| format!("plugin:{}:{name}", summary.id)), scope: "plugin".to_string(), origin: "plugin".to_string(), provider: "codex".to_string(), path: path.clone(), plugin_id: Some(summary.id.clone()), plugin_name: Some(summary.display_name.clone()), enabled: bool_at(skill, &["/enabled"], true), editable: false, fingerprint: path.as_deref().and_then(|p| skill_library::skill_bundle_fingerprint(Path::new(p)).ok().map(|value| value.0)), version: summary.version.clone() };
                            merge_item(&mut groups, format!("plugin:{}:{}", summary.id, normalize_skill_name(&name)), name, string_at(skill, &["/interface/displayName", "/name"]), string_at(skill, &["/description", "/interface/shortDescription"]), location, summary.version.clone(), path.as_deref().and_then(|p| preview(Path::new(p))));
                        }
                    }
                }
            }
        }
        Err(error) => issues.push(issue("codex", "warning", error, None)),
    }
    let mut items = groups.into_values().collect::<Vec<_>>();
    for item in &mut items {
        for location in &mut item.locations {
            let Some(path) = location.path.as_deref() else {
                continue;
            };
            let path = Path::new(path);
            let definition = if path.is_dir() {
                path.join("SKILL.md")
            } else {
                path.to_path_buf()
            };
            location.file_modified_at = std::fs::metadata(&definition)
                .ok()
                .and_then(|metadata| metadata.modified().ok())
                .map(|time| chrono::DateTime::<Utc>::from(time).to_rfc3339());
            if let Some((contents, _)) = preview(&definition) {
                location.version = skill_library::frontmatter_value(&contents, "version")
                    .or(location.version.take());
                location.updated_at = skill_library::frontmatter_value(&contents, "updated_at");
            }
        }
    }

    items.sort_by(|left, right| {
        left.display_name
            .to_lowercase()
            .cmp(&right.display_name.to_lowercase())
    });
    Ok(SkillInventory {
        project_id: project_id.to_string(),
        scanned_at: Utc::now().to_rfc3339(),
        items,
        issues,
        truncated,
    })
}

#[tauri::command]
pub async fn list_skill_inventory(
    app: AppHandle,
    project_id: String,
    force_reload: Option<bool>,
    state: State<'_, AppState>,
) -> Result<SkillInventory, String> {
    build_inventory(&app, &project_id, force_reload.unwrap_or(false), &state).await
}

fn parse_plugin_items(value: &Value, installed: bool) -> Vec<PluginCatalogItem> {
    let array = value
        .pointer("/plugins")
        .and_then(Value::as_array)
        .or_else(|| value.pointer("/items").and_then(Value::as_array))
        .or_else(|| value.as_array())
        .cloned()
        .unwrap_or_default();
    array
        .into_iter()
        .map(|item| plugin_from_summary(&item, installed))
        .collect()
}

#[tauri::command]
pub async fn search_skill_plugins(
    _app: AppHandle,
    project_id: String,
    query: String,
    cursor: Option<String>,
    state: State<'_, AppState>,
) -> Result<PluginSearchPage, String> {
    let _mode_guard = crate::product_mode::begin_advanced(&state.db)?;
    let project = state.db.get_project(&project_id)?;
    let mut client = Client::start(Path::new(&project.workspace_path))
        .await
        .map_err(|error| error.to_string())?;
    let mut issues = Vec::new();
    let normalized = searchable(&query);
    let response = client.call("plugin/search", json!({ "searchTerm": query, "cursor": cursor, "limit": 30, "scope": "global", "cwds": [project.workspace_path] })).await;
    let (items, next_cursor) = match response {
        Ok(value) => (
            parse_plugin_items(&value, false),
            value
                .pointer("/nextCursor")
                .and_then(Value::as_str)
                .map(str::to_string),
        ),
        Err(error) => {
            issues.push(issue(
                "plugin/search",
                "info",
                format!("Search is unavailable; showing the public plugin list instead ({error})."),
                None,
            ));
            let value = client
                .call(
                    "plugin/list",
                    json!({ "cwds": [project.workspace_path], "forceRefetch": false }),
                )
                .await?;
            let offset = cursor
                .as_deref()
                .and_then(|value| value.strip_prefix("offset:"))
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(0);
            let mut fallback = parse_plugin_items(&value, false)
                .into_iter()
                .filter(|item| {
                    normalized.is_empty()
                        || [
                            item.name.as_str(),
                            item.display_name.as_str(),
                            item.description.as_str(),
                            item.short_description.as_str(),
                            item.category.as_deref().unwrap_or(""),
                        ]
                        .iter()
                        .any(|value| searchable(value).contains(&normalized))
                })
                .collect::<Vec<_>>();
            let next = if offset + 30 < fallback.len() {
                Some(format!("offset:{}", offset + 30))
            } else {
                None
            };
            fallback = fallback.into_iter().skip(offset).take(30).collect();
            (fallback, next)
        }
    };
    Ok(PluginSearchPage {
        query,
        items,
        next_cursor,
        issues,
    })
}

#[tauri::command]
pub async fn read_skill_plugin(
    _app: AppHandle,
    project_id: String,
    plugin_name: String,
    state: State<'_, AppState>,
) -> Result<PluginDetail, String> {
    let _mode_guard = crate::product_mode::begin_advanced(&state.db)?;
    let project = state.db.get_project(&project_id)?;
    let mut client = Client::start(Path::new(&project.workspace_path)).await?;
    let value = client
        .call("plugin/read", json!({ "pluginName": plugin_name }))
        .await?;
    let summary = plugin_from_summary(value.get("summary").unwrap_or(&value), true);
    let skills = value
        .pointer("/skills")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|skill| PluginSkillSummary {
            name: string_at(&skill, &["/name"]),
            display_name: Some(string_at(&skill, &["/interface/displayName", "/name"]))
                .filter(|s| !s.is_empty()),
            description: string_at(&skill, &["/description", "/interface/shortDescription"]),
            short_description: Some(string_at(&skill, &["/interface/shortDescription"]))
                .filter(|s| !s.is_empty()),
            enabled: bool_at(&skill, &["/enabled"], true),
            path: Some(string_at(&skill, &["/path"])).filter(|s| !s.is_empty()),
        })
        .collect();
    let apps = value
        .pointer("/apps")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|app| PluginAppSummary {
            id: string_at(&app, &["/id", "/name"]),
            name: string_at(&app, &["/name", "/id"]),
            description: Some(string_at(&app, &["/description"])).filter(|s| !s.is_empty()),
            install_url: Some(string_at(&app, &["/installUrl", "/url"])).filter(|s| !s.is_empty()),
            category: Some(string_at(&app, &["/category"])).filter(|s| !s.is_empty()),
        })
        .collect();
    let hooks = value
        .pointer("/hooks")
        .and_then(Value::as_object)
        .map(|hooks| {
            hooks
                .keys()
                .map(|key| PluginHookSummary {
                    key: key.clone(),
                    event_name: None,
                })
                .collect()
        })
        .unwrap_or_default();
    Ok(PluginDetail {
        summary,
        skills,
        mcp_servers: value
            .pointer("/mcpServers")
            .and_then(Value::as_object)
            .map(|servers| servers.keys().cloned().collect())
            .unwrap_or_default(),
        apps,
        hooks,
    })
}

#[tauri::command]
pub async fn install_skill_plugin(
    _app: AppHandle,
    project_id: String,
    plugin_name: String,
    state: State<'_, AppState>,
) -> Result<PluginInstallResult, String> {
    let _mode_guard = crate::product_mode::begin_advanced(&state.db)?;
    let project = state.db.get_project(&project_id)?;
    let mut client = Client::start(Path::new(&project.workspace_path)).await?;
    let value = client
        .call("plugin/install", json!({ "pluginName": plugin_name }))
        .await?;
    let apps = value
        .pointer("/appsNeedingAuth")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
        .into_iter()
        .map(|app| PluginAppSummary {
            id: string_at(&app, &["/id", "/name"]),
            name: string_at(&app, &["/name", "/id"]),
            description: Some(string_at(&app, &["/description"])).filter(|s| !s.is_empty()),
            install_url: Some(string_at(&app, &["/installUrl", "/url"])).filter(|s| !s.is_empty()),
            category: Some(string_at(&app, &["/category"])).filter(|s| !s.is_empty()),
        })
        .collect();
    Ok(PluginInstallResult {
        installed: true,
        auth_policy: Some(string_at(&value, &["/authPolicy"])).filter(|s| !s.is_empty()),
        apps_needing_auth: apps,
        new_session_required: true,
    })
}

#[tauri::command]
pub async fn uninstall_skill_plugin(
    _app: AppHandle,
    project_id: String,
    plugin_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let _mode_guard = crate::product_mode::begin_advanced(&state.db)?;
    let project = state.db.get_project(&project_id)?;
    let mut client = Client::start(Path::new(&project.workspace_path)).await?;
    client
        .call("plugin/uninstall", json!({ "pluginId": plugin_id }))
        .await
        .map(|_| ())
}

#[tauri::command]
pub async fn set_skill_enabled(
    app: AppHandle,
    project_id: String,
    path: String,
    enabled: bool,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let app_data =
        crate::native_paths::app_data_dir(app.app_handle()).map_err(|error| error.to_string())?;
    let core_root = bundled_skills::core_root(&app, &app_data)?;
    let requested = std::fs::canonicalize(&path).unwrap_or_else(|_| PathBuf::from(&path));
    if requested.starts_with(&core_root) {
        return Err("Bundled CNERD Core skills are always enabled.".to_string());
    }
    if !Path::new(&path).join("SKILL.md").is_file() {
        return Err(
            "Only a local skill folder with SKILL.md can be enabled or disabled.".to_string(),
        );
    }
    let project = state.db.get_project(&project_id)?;
    let mut client = Client::start(Path::new(&project.workspace_path)).await?;
    client
        .call(
            "skills/config/write",
            json!({ "path": path, "enabled": enabled }),
        )
        .await
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_normalize_for_human_search() {
        assert_eq!(normalize_skill_name("Understand_First"), "understand first");
        assert_eq!(
            normalize_skill_name("Operation Integrity"),
            normalize_skill_name("operational-integrity")
        );
        assert_eq!(
            normalize_skill_name("Operational-Integrity"),
            "operational integrity"
        );
    }
    #[test]
    fn plugin_summary_reads_interface_fields() {
        let item = plugin_from_summary(
            &json!({"id":"demo","name":"demo","interface":{"displayName":"Demo","shortDescription":"A demo"},"version":"1.2.3"}),
            false,
        );
        assert_eq!(item.display_name, "Demo");
        assert_eq!(item.version.as_deref(), Some("1.2.3"));
    }

    #[cfg(unix)]
    #[test]
    fn source_identity_collapses_symlink_and_physical_paths() {
        use std::os::unix::fs::symlink;

        let root =
            std::env::temp_dir().join(format!("cnerd-skill-source-id-{}", uuid::Uuid::new_v4()));
        let physical = root.join("physical");
        let alias = root.join("alias");
        std::fs::create_dir_all(&physical).expect("create physical source");
        symlink(&physical, &alias).expect("create source alias");

        assert_eq!(source_id(&physical), source_id(&alias));

        std::fs::remove_dir_all(root).expect("remove source fixture");
    }

    #[test]
    fn skill_metadata_reads_both_folder_and_definition_paths() {
        let root =
            std::env::temp_dir().join(format!("cnerd-skill-metadata-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let file = root.join("SKILL.md");
        std::fs::write(&file, "---\nname: demo\nmetadata:\n  version: \"1.0.1\"\n  updated_at: \"2026-09-13T19:22:34-04:00\"\n---\n# Demo").unwrap();
        let (contents, truncated) = preview(&root).unwrap();
        assert!(!truncated);
        assert_eq!(preview(&file).unwrap().0, contents);
        assert_eq!(
            skill_library::frontmatter_value(&contents, "version").as_deref(),
            Some("1.0.1")
        );
        assert_eq!(
            skill_library::frontmatter_value(&contents, "updated_at").as_deref(),
            Some("2026-09-13T19:22:34-04:00")
        );
        assert_eq!(
            skill_library::frontmatter_value("---\nname: demo\n---\n# Demo", "version"),
            None
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn duplicate_locations_are_grouped_without_losing_conflicts() {
        let mut groups = BTreeMap::new();
        let location = |id: &str, fingerprint: &str| SkillLocation {
            updated_at: None,
            file_modified_at: None,
            id: id.to_string(),
            scope: "user".to_string(),
            origin: "codex".to_string(),
            provider: "codex".to_string(),
            path: Some(id.to_string()),
            plugin_id: None,
            plugin_name: None,
            enabled: true,
            editable: true,
            fingerprint: Some(fingerprint.to_string()),
            version: None,
        };
        merge_item(
            &mut groups,
            "demo".to_string(),
            "demo".to_string(),
            "Demo".to_string(),
            "".to_string(),
            location("one", "same"),
            None,
            None,
        );
        merge_item(
            &mut groups,
            "demo".to_string(),
            "demo".to_string(),
            "Demo".to_string(),
            "".to_string(),
            location("two", "same"),
            None,
            None,
        );
        assert_eq!(groups["demo"].conflict_state, "identical-copies");
        merge_item(
            &mut groups,
            "demo".to_string(),
            "demo".to_string(),
            "Demo".to_string(),
            "".to_string(),
            location("three", "different"),
            None,
            None,
        );
        assert_eq!(groups["demo"].conflict_state, "different-content");
        assert_eq!(groups["demo"].locations.len(), 3);
    }

    #[test]
    fn runtime_evidence_upgrades_the_same_library_location_to_available() {
        let mut groups = BTreeMap::new();
        let path = "/tmp/demo";
        merge_item(
            &mut groups,
            "demo".to_string(),
            "demo".to_string(),
            "Demo".to_string(),
            "".to_string(),
            SkillLocation {
                updated_at: None,
                file_modified_at: None,
                id: path.to_string(),
                scope: "library".to_string(),
                origin: "cnerd-library".to_string(),
                provider: "library".to_string(),
                path: Some(path.to_string()),
                plugin_id: None,
                plugin_name: None,
                enabled: false,
                editable: true,
                fingerprint: Some("same".to_string()),
                version: None,
            },
            None,
            None,
        );
        merge_item(
            &mut groups,
            "demo".to_string(),
            "demo".to_string(),
            "Demo".to_string(),
            "".to_string(),
            SkillLocation {
                updated_at: None,
                file_modified_at: None,
                id: path.to_string(),
                scope: "personal".to_string(),
                origin: "codex".to_string(),
                provider: "codex".to_string(),
                path: Some(path.to_string()),
                plugin_id: None,
                plugin_name: None,
                enabled: true,
                editable: false,
                fingerprint: Some("same".to_string()),
                version: None,
            },
            None,
            None,
        );

        let item = &groups["demo"];
        assert_eq!(item.locations.len(), 1);
        assert_eq!(item.locations[0].origin, "codex");
        assert!(item.locations[0].enabled);
        assert_eq!(item.status, "available");
        assert_eq!(item.conflict_state, "none");
    }

    #[test]
    fn saved_alternatives_do_not_block_a_verified_runtime_definition() {
        let mut groups = BTreeMap::new();
        let mut add = |id: &str, origin: &str, enabled: bool, hash: Option<&str>| {
            merge_item(
                &mut groups,
                "demo".into(),
                "demo".into(),
                "Demo".into(),
                "".into(),
                SkillLocation {
                    updated_at: None,
                    file_modified_at: None,
                    id: id.into(),
                    scope: if origin == "cnerd-core" {
                        "core"
                    } else {
                        "library"
                    }
                    .into(),
                    origin: origin.into(),
                    provider: "shared".into(),
                    path: Some(id.into()),
                    plugin_id: None,
                    plugin_name: None,
                    enabled,
                    editable: origin != "cnerd-core",
                    fingerprint: hash.map(str::to_string),
                    version: None,
                },
                None,
                None,
            );
        };
        // Saved alternatives remain visible and still require a source choice.
        add("saved-one", "cnerd-library", false, Some("old"));
        add("saved-two", "cnerd-library", false, Some("custom"));
        add("core", "cnerd-core", true, Some("current"));
        let item = &groups["demo"];
        assert_eq!(item.status, "available");
        assert_eq!(item.conflict_state, "different-content");
        assert_eq!(item.locations.len(), 3);
    }

    #[test]
    fn different_or_unverified_enabled_runtime_copies_still_need_attention() {
        for second_hash in [Some("other"), None] {
            let mut groups = BTreeMap::new();
            for (id, hash) in [("one", Some("current")), ("two", second_hash)] {
                merge_item(
                    &mut groups,
                    "demo".into(),
                    "demo".into(),
                    "Demo".into(),
                    "".into(),
                    SkillLocation {
                        updated_at: None,
                        file_modified_at: None,
                        id: id.into(),
                        scope: "personal".into(),
                        origin: "codex".into(),
                        provider: "codex".into(),
                        path: Some(id.into()),
                        plugin_id: None,
                        plugin_name: None,
                        enabled: true,
                        editable: true,
                        fingerprint: hash.map(str::to_string),
                        version: None,
                    },
                    None,
                    None,
                );
            }
            assert_eq!(groups["demo"].status, "needs-attention");
            assert_eq!(
                groups["demo"].conflict_state,
                if second_hash.is_some() {
                    "different-content"
                } else {
                    "unknown-equivalence"
                }
            );
        }
    }

    #[test]
    fn differing_saved_copies_without_an_active_definition_need_source_selection() {
        let mut groups = BTreeMap::new();
        for id in ["one", "two"] {
            merge_item(
                &mut groups,
                "demo".into(),
                "demo".into(),
                "Demo".into(),
                "".into(),
                SkillLocation {
                    updated_at: None,
                    file_modified_at: None,
                    id: id.into(),
                    scope: "library".into(),
                    origin: "cnerd-library".into(),
                    provider: "shared".into(),
                    path: Some(id.into()),
                    plugin_id: None,
                    plugin_name: None,
                    enabled: false,
                    editable: true,
                    fingerprint: Some(id.into()),
                    version: None,
                },
                None,
                None,
            );
        }
        assert_eq!(groups["demo"].status, "needs-attention");
        assert_eq!(groups["demo"].conflict_state, "different-content");
    }

    #[test]
    fn copies_without_fingerprints_require_source_review() {
        let mut groups = BTreeMap::new();
        for path in ["/tmp/one", "/tmp/two"] {
            merge_item(
                &mut groups,
                "demo".to_string(),
                "demo".to_string(),
                "Demo".to_string(),
                "".to_string(),
                SkillLocation {
                    updated_at: None,
                    file_modified_at: None,
                    id: path.to_string(),
                    scope: "personal".to_string(),
                    origin: "codex".to_string(),
                    provider: "codex".to_string(),
                    path: Some(path.to_string()),
                    plugin_id: None,
                    plugin_name: None,
                    enabled: true,
                    editable: false,
                    fingerprint: None,
                    version: None,
                },
                None,
                None,
            );
        }

        assert_eq!(groups["demo"].conflict_state, "unknown-equivalence");
        assert_eq!(groups["demo"].status, "needs-attention");
    }
}
