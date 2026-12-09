use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::Path,
};

use chrono::Utc;
use sha2::{Digest, Sha256};

use crate::core::{
    AgentGroup, AgentLibraryEntry, BundledSkill, LibraryItem, LibraryScanRootResult, Project,
    ProjectAssetRecommendation, ProjectRecommendationConflict, ProjectRecommendationContext,
    ProjectRecommendationExclusion, ProjectRecommendationPreferences, ProjectRecommendationReport,
    ProjectRecommendationVariant,
};

const MAX_SCANNED_ENTRIES: usize = 512;
const MAX_SCAN_DEPTH: usize = 5;
const MAX_SCANNED_TEXT_BYTES: usize = 128 * 1024;
const MAX_SKILL_RECOMMENDATIONS: usize = 12;
const MAX_AGENT_RECOMMENDATIONS: usize = 8;
const MAX_EXCLUSIONS: usize = 40;
const RECOMMENDATION_RULE_VERSION: &str = "project-capabilities-v1";

#[derive(Default)]
struct WorkspaceSignals {
    paths: Vec<String>,
    terms: BTreeSet<String>,
    content_digests: Vec<String>,
    warnings: Vec<String>,
    code: Vec<String>,
    ui: Vec<String>,
    tests: Vec<String>,
    deployment: Vec<String>,
    automation: Vec<String>,
    truncated: bool,
}

pub fn recommend_agent_group(project: &Project, groups: &[AgentGroup]) -> Option<String> {
    let candidates = groups
        .iter()
        .filter(|group| group.state == "active" && group.valid)
        .collect::<Vec<_>>();
    let signals = inspect_workspace(project);
    let evidence = &signals.paths;
    let code_project = project.workspace_kind == "git" || !signals.code.is_empty();
    let native_project = evidence.iter().any(|item| {
        let item = item.to_ascii_lowercase();
        item == "cargo.toml"
            || item == "pubspec.yaml"
            || item.ends_with(".sln")
            || item.ends_with(".xcodeproj")
    });
    let web_project = !native_project && !signals.ui.is_empty();
    let corpus = format!(
        "{} {} {}",
        project.name.to_ascii_lowercase(),
        project.workspace_path.to_ascii_lowercase(),
        evidence.join(" ")
    );

    let mut best: Option<(&AgentGroup, i32)> = None;
    for group in candidates {
        let team = format!(
            "{} {} {}",
            group.name.to_ascii_lowercase(),
            group.category.to_ascii_lowercase(),
            group.description.to_ascii_lowercase()
        );
        let mut score = keyword_overlap_score(&team, &corpus);
        if code_project && (team.contains("software") || team.contains("development")) {
            score += 100;
        }
        if web_project && team.contains("web") {
            score += 120;
        }
        score += category_signal_score(&team, &corpus);

        if best.is_none_or(|(_, best_score)| score > best_score) {
            best = Some((group, score));
        }
    }

    best.filter(|(_, score)| *score > 0)
        .map(|(group, _)| group.id.clone())
}

pub fn recommend_project_assets(
    project: &Project,
    preferences: Option<&ProjectRecommendationPreferences>,
    bundled_skills: &[BundledSkill],
    library_items: &[LibraryItem],
    agent_library: &[AgentLibraryEntry],
    scan_roots: Vec<String>,
    mut warnings: Vec<String>,
    scan_root_results: Vec<LibraryScanRootResult>,
    library_truncated: bool,
) -> ProjectRecommendationReport {
    let signals = inspect_workspace(project);
    warnings.extend(signals.warnings.iter().cloned());
    let context = resolve_project_context(project, preferences, &signals);
    let mut skills = Vec::new();
    let mut agents = Vec::new();
    let mut general_practices = Vec::new();
    let mut excluded = Vec::new();
    let mut conflicts = Vec::new();
    let mut seen_skill_names = BTreeSet::new();

    let mut bundled = bundled_skills.iter().collect::<Vec<_>>();
    bundled.sort_by(|left, right| left.name.cmp(&right.name));
    for skill in bundled {
        if skill.core || skill.installed_state != "missing" {
            seen_skill_names.insert(canonical_name(&skill.name));
            push_exclusion(
                &mut excluded,
                "skill",
                &skill.name,
                &skill.display_name,
                "already-present",
                if skill.core {
                    "CNERD Core already provides this skill to the project."
                } else {
                    "This skill is already available in the project."
                },
            );
            continue;
        }
        let canonical = canonical_name(&skill.name);
        if is_baseline_practice(&canonical) {
            seen_skill_names.insert(canonical);
            general_practices.push(baseline_recommendation(
                format!("skill:bundled:{}", skill.name),
                skill.name.clone(),
                skill.display_name.clone(),
                skill.description.clone(),
                "bundled",
                None,
                Some(skill.fingerprint.clone()),
            ));
            continue;
        }
        let candidate_text = format!("{} {}", skill.name, skill.description);
        match recommendation_match(&candidate_text, &context) {
            Ok((capability, explicit)) => {
                seen_skill_names.insert(canonical);
                skills.push(matched_recommendation(
                    "skill",
                    format!("skill:bundled:{}", skill.name),
                    skill.name.clone(),
                    skill.display_name.clone(),
                    skill.description.clone(),
                    "bundled",
                    None,
                    Some(skill.fingerprint.clone()),
                    None,
                    &capability,
                    explicit,
                    &context,
                ));
            }
            Err((code, reason)) => push_exclusion(
                &mut excluded,
                "skill",
                &skill.name,
                &skill.display_name,
                code,
                reason,
            ),
        }
    }

    let mut variants: BTreeMap<String, Vec<&LibraryItem>> = BTreeMap::new();
    for item in library_items
        .iter()
        .filter(|item| item.kind == "skill" && item.valid)
    {
        variants
            .entry(canonical_name(&item.name))
            .or_default()
            .push(item);
    }
    for (canonical, mut candidates) in variants {
        candidates.sort_by(|left, right| left.source_path.cmp(&right.source_path));
        let fingerprints = candidates
            .iter()
            .map(|item| item.fingerprint.as_str())
            .collect::<BTreeSet<_>>();
        if fingerprints.len() > 1 {
            conflicts.push(ProjectRecommendationConflict {
                name: candidates[0].name.clone(),
                variants: candidates
                    .iter()
                    .map(|item| ProjectRecommendationVariant {
                        source_path: item.source_path.clone(),
                        fingerprint: item.fingerprint.clone(),
                    })
                    .collect(),
            });
            push_exclusion(
                &mut excluded,
                "skill",
                &candidates[0].id,
                &candidates[0].name,
                "conflicting-variants",
                "Different contents share this skill name; choose a source manually.",
            );
            continue;
        }
        let item = candidates[0];
        if item.project_state != "missing" {
            push_exclusion(
                &mut excluded,
                "skill",
                &item.id,
                &item.name,
                "already-present",
                "This skill is already attached or has a project version.",
            );
            continue;
        }
        if seen_skill_names.contains(&canonical) {
            push_exclusion(
                &mut excluded,
                "skill",
                &item.id,
                &item.name,
                "equivalent-candidate",
                "An equivalent candidate is already represented.",
            );
            continue;
        }
        if is_baseline_practice(&canonical) {
            seen_skill_names.insert(canonical);
            general_practices.push(baseline_recommendation(
                format!("skill:library:{}", item.id),
                item.id.clone(),
                item.name.clone(),
                item.description.clone(),
                "library",
                Some(item.source_path.clone()),
                Some(item.fingerprint.clone()),
            ));
            continue;
        }
        let candidate_text =
            candidate_capability_input(&item.name, &item.description, &item.content_preview);
        match recommendation_match(&candidate_text, &context) {
            Ok((capability, explicit)) => {
                seen_skill_names.insert(canonical);
                skills.push(matched_recommendation(
                    "skill",
                    format!("skill:library:{}", item.id),
                    item.id.clone(),
                    item.name.clone(),
                    item.description.clone(),
                    "library",
                    Some(item.source_path.clone()),
                    Some(item.fingerprint.clone()),
                    None,
                    &capability,
                    explicit,
                    &context,
                ));
            }
            Err((code, reason)) => {
                push_exclusion(&mut excluded, "skill", &item.id, &item.name, code, reason)
            }
        }
    }

    for entry in agent_library
        .iter()
        .filter(|entry| entry.profile.state == "active")
    {
        let profile = &entry.profile;
        if entry.project_state != "missing" {
            push_exclusion(
                &mut excluded,
                "agent",
                &profile.id,
                &profile.name,
                "already-present",
                "This agent is already attached or has a project version.",
            );
            continue;
        }
        let candidate_text = candidate_capability_input(
            &format!("{} {}", profile.name, profile.role),
            &profile.description,
            &profile.base_instructions,
        );
        match recommendation_match(&candidate_text, &context) {
            Ok((capability, explicit)) => agents.push(matched_recommendation(
                "agent",
                format!("agent:library:{}", profile.id),
                profile.id.clone(),
                profile.name.clone(),
                profile.description.clone(),
                "library",
                None,
                entry.source_fingerprint.clone(),
                Some(profile.revision),
                &capability,
                explicit,
                &context,
            )),
            Err((code, reason)) => push_exclusion(
                &mut excluded,
                "agent",
                &profile.id,
                &profile.name,
                code,
                reason,
            ),
        }
    }

    sort_recommendations(&mut skills);
    sort_recommendations(&mut agents);
    sort_recommendations(&mut general_practices);
    skills.truncate(MAX_SKILL_RECOMMENDATIONS);
    agents.truncate(MAX_AGENT_RECOMMENDATIONS);
    excluded.truncate(MAX_EXCLUSIONS);
    warnings.sort();
    warnings.dedup();
    conflicts.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
    let project_fingerprint = recommendation_fingerprint(
        project,
        preferences,
        &context,
        &signals,
        bundled_skills,
        library_items,
        agent_library,
        &scan_roots,
    );
    let status = if context.status == "insufficient-context" {
        "insufficient-context"
    } else if library_truncated || signals.truncated || !warnings.is_empty() {
        "ready-with-warnings"
    } else {
        "ready"
    };
    let report_id = hash_parts(&[
        RECOMMENDATION_RULE_VERSION,
        &project.id,
        &project_fingerprint,
        status,
    ]);

    ProjectRecommendationReport {
        report_id,
        project_id: project.id.clone(),
        scanned_at: Utc::now().to_rfc3339(),
        project_fingerprint,
        scan_roots,
        skills,
        agents,
        general_practices,
        excluded,
        context,
        status: status.to_string(),
        rule_version: RECOMMENDATION_RULE_VERSION.to_string(),
        warnings,
        truncated: library_truncated || signals.truncated,
        conflicts,
        scan_root_results,
        library_scan_truncated: library_truncated,
        project_scan_truncated: signals.truncated,
    }
}

fn sort_recommendations(items: &mut [ProjectAssetRecommendation]) {
    items.sort_by(|left, right| {
        right
            .score
            .cmp(&left.score)
            .then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
            .then_with(|| left.id.cmp(&right.id))
    });
}

fn recommendation_match(
    candidate_text: &str,
    context: &ProjectRecommendationContext,
) -> Result<(String, bool), (&'static str, &'static str)> {
    let (capabilities, explicit) = candidate_capabilities(candidate_text);
    if capabilities.is_empty() {
        return Err((
            "unknown-applicability",
            "The candidate does not declare a capability CNERD can compare with this project's needs.",
        ));
    }
    if let Some(capability) = capabilities
        .iter()
        .find(|capability| context.excluded_capabilities.contains(*capability))
    {
        let _ = capability;
        return Err((
            "explicitly-excluded",
            "The project explicitly excludes this candidate's capability.",
        ));
    }
    capabilities
        .into_iter()
        .find(|capability| context.capabilities.contains(capability))
        .map(|capability| (capability, explicit))
        .ok_or((
            "no-required-capability",
            "No specific project need matches this candidate's declared capability.",
        ))
}

#[allow(clippy::too_many_arguments)]
fn matched_recommendation(
    kind: &str,
    id: String,
    candidate_id: String,
    name: String,
    description: String,
    source_kind: &str,
    source_path: Option<String>,
    fingerprint: Option<String>,
    source_revision: Option<i64>,
    capability: &str,
    explicit: bool,
    context: &ProjectRecommendationContext,
) -> ProjectAssetRecommendation {
    let match_class = if context.provenance == "user-confirmed" || explicit {
        "direct"
    } else {
        "supported"
    };
    build_recommendation(
        kind,
        id,
        candidate_id,
        name,
        description,
        source_kind,
        source_path,
        fingerprint,
        source_revision,
        if match_class == "direct" { 200 } else { 100 },
        match_class,
        capability,
        format!(
            "Matches the project's {} need from {}.",
            capability.replace('-', " "),
            provenance_label(&context.provenance)
        ),
        context.evidence.clone(),
        "capability-intersection-v1",
    )
}

#[allow(clippy::too_many_arguments)]
fn build_recommendation(
    kind: &str,
    id: String,
    candidate_id: String,
    name: String,
    description: String,
    source_kind: &str,
    source_path: Option<String>,
    fingerprint: Option<String>,
    source_revision: Option<i64>,
    score: i32,
    match_class: &str,
    capability: &str,
    reason: String,
    evidence: Vec<String>,
    rule_id: &str,
) -> ProjectAssetRecommendation {
    ProjectAssetRecommendation {
        id,
        kind: kind.to_string(),
        candidate_id,
        name,
        description,
        source_kind: source_kind.to_string(),
        source_path,
        fingerprint,
        score,
        match_class: match_class.to_string(),
        capability: capability.to_string(),
        reason,
        evidence,
        rule_id: rule_id.to_string(),
        source_revision,
    }
}

fn baseline_recommendation(
    id: String,
    candidate_id: String,
    name: String,
    description: String,
    source_kind: &str,
    source_path: Option<String>,
    fingerprint: Option<String>,
) -> ProjectAssetRecommendation {
    build_recommendation(
        "skill",
        id,
        candidate_id,
        name,
        description,
        source_kind,
        source_path,
        fingerprint,
        None,
        10,
        "baseline",
        "general-practice",
        "General practice available for any project; it is not a project-specific match."
            .to_string(),
        vec!["CNERD general practices".to_string()],
        "baseline-explicit",
    )
}

fn push_exclusion(
    excluded: &mut Vec<ProjectRecommendationExclusion>,
    kind: &str,
    candidate_id: &str,
    name: &str,
    reason_code: &str,
    reason: &str,
) {
    if excluded.len() < MAX_EXCLUSIONS {
        excluded.push(ProjectRecommendationExclusion {
            kind: kind.to_string(),
            candidate_id: candidate_id.to_string(),
            name: name.to_string(),
            reason_code: reason_code.to_string(),
            reason: reason.to_string(),
        });
    }
}

fn is_baseline_practice(name: &str) -> bool {
    matches!(
        name,
        "operation-integrity" | "operational-integrity" | "understand-first"
    )
}

fn provenance_label(value: &str) -> &'static str {
    match value {
        "user-confirmed" => "the saved project purpose",
        "applied-team" => "the applied Agent Team",
        "workspace" => "recognized project files",
        _ => "available project context",
    }
}

fn resolve_project_context(
    project: &Project,
    preferences: Option<&ProjectRecommendationPreferences>,
    signals: &WorkspaceSignals,
) -> ProjectRecommendationContext {
    if let Some(preferences) = preferences.filter(|value| {
        !value.purpose.trim().is_empty()
            || !value.activity.trim().is_empty()
            || !value.domain.trim().is_empty()
            || !value.required_capabilities.is_empty()
            || !value.requested_outputs.is_empty()
    }) {
        let mut capabilities = normalize_capabilities(&preferences.required_capabilities);
        capabilities.extend(infer_capabilities(&format!(
            "{} {} {}",
            preferences.purpose, preferences.activity, preferences.domain
        )));
        capabilities.extend(output_capabilities(&preferences.requested_outputs));
        let excluded = normalize_capabilities(&preferences.excluded_capabilities);
        capabilities.retain(|capability| !excluded.contains(capability));
        return ProjectRecommendationContext {
            purpose: preferences.purpose.trim().to_string(),
            activity: preferences.activity.trim().to_string(),
            domain: preferences.domain.trim().to_string(),
            capabilities: capabilities.iter().cloned().collect(),
            requested_outputs: normalized_values(&preferences.requested_outputs),
            excluded_capabilities: excluded.into_iter().collect(),
            provenance: "user-confirmed".to_string(),
            status: if capabilities.is_empty() {
                "insufficient-context"
            } else {
                "ready"
            }
            .to_string(),
            evidence: vec!["Saved project purpose".to_string()],
        };
    }
    if let Some(group) = project
        .applied_agent_group_snapshot
        .as_deref()
        .and_then(|snapshot| serde_json::from_str::<AgentGroup>(snapshot).ok())
    {
        let corpus = format!("{} {} {}", group.name, group.category, group.description);
        let capabilities = infer_capabilities(&corpus);
        if !capabilities.is_empty() {
            return ProjectRecommendationContext {
                purpose: if group.description.trim().is_empty() {
                    group.name.clone()
                } else {
                    group.description.clone()
                },
                activity: infer_activity(&corpus),
                domain: infer_domain(&corpus),
                capabilities: capabilities.into_iter().collect(),
                requested_outputs: Vec::new(),
                excluded_capabilities: Vec::new(),
                provenance: "applied-team".to_string(),
                status: "ready".to_string(),
                evidence: vec![format!(
                    "Applied Agent Team: {} (revision {})",
                    group.name,
                    project
                        .applied_agent_group_revision
                        .unwrap_or(group.revision)
                )],
            };
        }
    }
    let mut capabilities = BTreeSet::new();
    if !signals.code.is_empty() {
        capabilities.insert("software-development".to_string());
    }
    if !signals.ui.is_empty() {
        capabilities.insert("frontend-development".to_string());
    }
    if !signals.tests.is_empty() {
        capabilities.insert("software-testing".to_string());
    }
    if !signals.deployment.is_empty() {
        capabilities.insert("software-deployment".to_string());
    }
    if !signals.automation.is_empty() {
        capabilities.insert("automation".to_string());
    }
    let evidence = signals
        .code
        .iter()
        .chain(signals.ui.iter())
        .chain(signals.tests.iter())
        .take(4)
        .cloned()
        .collect();
    ProjectRecommendationContext {
        purpose: if capabilities.is_empty() {
            String::new()
        } else {
            "Software work inferred from recognized project files".to_string()
        },
        activity: if capabilities.is_empty() {
            String::new()
        } else {
            "software-development".to_string()
        },
        domain: String::new(),
        capabilities: capabilities.iter().cloned().collect(),
        requested_outputs: Vec::new(),
        excluded_capabilities: Vec::new(),
        provenance: if capabilities.is_empty() {
            "unknown"
        } else {
            "workspace"
        }
        .to_string(),
        status: if capabilities.is_empty() {
            "insufficient-context"
        } else {
            "ready"
        }
        .to_string(),
        evidence,
    }
}

fn candidate_capabilities(text: &str) -> (BTreeSet<String>, bool) {
    let text = text.to_ascii_lowercase();
    let affirmative = text.split("do not use").next().unwrap_or(&text);
    if let Some(values) = affirmative.lines().find_map(|line| {
        let line = line.trim().trim_start_matches(['-', '*']);
        ["cnerd-capabilities:", "capabilities:"]
            .iter()
            .find_map(|prefix| line.strip_prefix(prefix))
    }) {
        let values = values
            .trim()
            .trim_matches(['[', ']'])
            .split(',')
            .map(|value| value.trim().trim_matches(['\'', '"']).to_string())
            .collect::<Vec<_>>();
        return (normalize_capabilities(&values), true);
    }
    let normalized = normalized_text(affirmative);
    let mut capabilities = infer_capabilities(affirmative);
    for (capability, negative_phrases) in [
        (
            "image-generation",
            &["do not generate images", "must not generate images"][..],
        ),
        (
            "static-site-publishing",
            &["do not publish websites", "must not deploy websites"][..],
        ),
        (
            "openai-integration",
            &["do not use openai", "not for openai integration"][..],
        ),
    ] {
        if any_phrase(&normalized, negative_phrases) {
            capabilities.remove(capability);
        }
    }
    (capabilities, false)
}

fn candidate_capability_input(name: &str, description: &str, details: &str) -> String {
    let declarations = details
        .lines()
        .filter(|line| {
            let line = line
                .trim()
                .trim_start_matches(['-', '*'])
                .to_ascii_lowercase();
            line.starts_with("cnerd-capabilities:") || line.starts_with("capabilities:")
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("{name} {description}\n{declarations}")
}

fn infer_capabilities(text: &str) -> BTreeSet<String> {
    let text = normalized_text(text);
    let mut result = BTreeSet::new();
    if (has_word(&text, "veterinary") || has_word(&text, "vet"))
        && any_phrase(
            &text,
            &["x ray", "x rays", "xray", "radiograph", "radiographs"],
        )
    {
        result.insert("veterinary-radiograph-analysis".to_string());
    }
    for (capability, phrases) in [
        ("excavation-management", &["excavation"][..]),
        ("field-service-coordination", &["field service"][..]),
        (
            "people-research",
            &["people research", "identity resolution"][..],
        ),
        (
            "software-development",
            &[
                "software development",
                "software developer",
                "software engineer",
                "full stack developer",
                "build application",
                "implement code",
            ][..],
        ),
        (
            "frontend-development",
            &[
                "frontend",
                "user interface",
                "user interfaces",
                "ui ux",
                "ui design",
            ][..],
        ),
        (
            "software-testing",
            &[
                "software test",
                "test automation",
                "test engineer",
                "software qa",
            ][..],
        ),
        (
            "software-deployment",
            &[
                "software deployment",
                "application deployment",
                "release application",
                "release workflow",
                "build and deploy",
            ][..],
        ),
        (
            "openai-integration",
            &[
                "openai api",
                "openai docs",
                "openai documentation",
                "codex configuration",
            ][..],
        ),
        (
            "pdf-creation",
            &["create pdf", "generate pdf", "pdf report", "pdf document"][..],
        ),
        (
            "pdf-extraction",
            &["read pdf", "extract pdf", "pdf extraction"][..],
        ),
        (
            "image-generation",
            &[
                "image generation",
                "generate images",
                "imagegen",
                "synthetic image",
                "create illustration",
            ][..],
        ),
        (
            "static-site-publishing",
            &[
                "publish website",
                "deploy website",
                "static site",
                "website hosting",
                "here now",
            ][..],
        ),
        (
            "automation",
            &["workflow automation", "task automation", "scheduler"][..],
        ),
    ] {
        if any_phrase(&text, phrases) {
            result.insert(capability.to_string());
        }
    }
    result
}

fn normalize_capabilities(values: &[String]) -> BTreeSet<String> {
    values
        .iter()
        .filter_map(|value| {
            let canonical = canonical_name(value);
            let normalized = match canonical.as_str() {
                "xray-analysis" | "x-ray-analysis" | "radiograph-review" | "veterinary-imaging" => {
                    "veterinary-radiograph-analysis"
                }
                "frontend" | "ui" | "ui-development" => "frontend-development",
                "software" | "development" | "software-engineering" => "software-development",
                "testing" | "qa" | "quality-assurance" => "software-testing",
                "openai" | "openai-docs" | "codex" => "openai-integration",
                "pdf" | "pdf-output" | "create-pdf" => "pdf-creation",
                "read-pdf" | "extract-pdf" => "pdf-extraction",
                "imagegen" | "generate-images" => "image-generation",
                "deployment" | "application-deployment" | "release-workflow" => {
                    "software-deployment"
                }
                "hosting" | "website-publishing" | "deploy-website" => "static-site-publishing",
                "excavation" => "excavation-management",
                "field-service" => "field-service-coordination",
                "identity-resolution" => "people-research",
                other => other,
            };
            (!normalized.is_empty()).then(|| normalized.to_string())
        })
        .collect()
}

fn output_capabilities(values: &[String]) -> BTreeSet<String> {
    values
        .iter()
        .filter_map(|value| {
            let value = normalized_text(value);
            if has_word(&value, "pdf") {
                Some("pdf-creation".to_string())
            } else if any_phrase(
                &value,
                &["illustration", "generated image", "synthetic image"],
            ) {
                Some("image-generation".to_string())
            } else if any_phrase(&value, &["website", "static site"]) {
                Some("static-site-publishing".to_string())
            } else {
                None
            }
        })
        .collect()
}

fn normalized_values(values: &[String]) -> Vec<String> {
    values
        .iter()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

fn infer_activity(text: &str) -> String {
    let text = normalized_text(text);
    if any_phrase(&text, &["software", "developer", "frontend", "application"]) {
        "software-development"
    } else if any_phrase(&text, &["analysis", "analyst", "review"]) {
        "analysis"
    } else {
        ""
    }
    .to_string()
}

fn infer_domain(text: &str) -> String {
    let text = normalized_text(text);
    if (has_word(&text, "veterinary") || has_word(&text, "vet"))
        && any_phrase(
            &text,
            &["x ray", "x rays", "xray", "radiograph", "radiographs"],
        )
    {
        "veterinary-imaging"
    } else if has_word(&text, "excavation") {
        "excavation"
    } else if any_phrase(&text, &["field service"]) {
        "field-service"
    } else {
        ""
    }
    .to_string()
}

fn normalized_text(value: &str) -> String {
    value
        .to_ascii_lowercase()
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn has_word(text: &str, word: &str) -> bool {
    format!(" {text} ").contains(&format!(" {} ", normalized_text(word)))
}
fn any_phrase(text: &str, phrases: &[&str]) -> bool {
    phrases.iter().any(|phrase| has_word(text, phrase))
}

fn inspect_workspace(project: &Project) -> WorkspaceSignals {
    let root = Path::new(&project.workspace_path);
    let mut signals = WorkspaceSignals::default();
    let mut pending = vec![(root.to_path_buf(), 0usize)];
    let mut text_bytes = 0usize;
    while let Some((directory, depth)) = pending.pop() {
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(error) => {
                signals.warnings.push(format!(
                    "Could not read project folder {}: {error}",
                    directory.to_string_lossy()
                ));
                continue;
            }
        };
        let remaining = MAX_SCANNED_ENTRIES.saturating_sub(signals.paths.len());
        let mut entries = entries
            .take(remaining.saturating_add(1))
            .flatten()
            .collect::<Vec<_>>();
        if entries.len() > remaining {
            entries.truncate(remaining);
            signals.truncated = true;
            signals.warnings.push(format!(
                "Project scan stopped at the {MAX_SCANNED_ENTRIES}-entry limit."
            ));
        }
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            if signals.paths.len() >= MAX_SCANNED_ENTRIES {
                signals.truncated = true;
                break;
            }
            let original_name = entry.file_name().to_string_lossy().to_string();
            let name = original_name.to_ascii_lowercase();
            if ignored_directory(&name) {
                continue;
            }
            let path = entry.path();
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(error) => {
                    signals.warnings.push(format!(
                        "Could not inspect project entry {}: {error}",
                        path.to_string_lossy()
                    ));
                    continue;
                }
            };
            if file_type.is_symlink() {
                continue;
            }
            let relative_original = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let relative = relative_original.to_ascii_lowercase();
            signals.paths.push(relative_original.clone());
            signals.terms.extend(tokenize(&relative_original));

            let mut searchable = relative.clone();
            if file_type.is_file()
                && text_bytes < MAX_SCANNED_TEXT_BYTES
                && should_read_text(&relative, &name)
            {
                let remaining = MAX_SCANNED_TEXT_BYTES - text_bytes;
                if let Ok(mut file) = fs::File::open(&path) {
                    let mut bytes = Vec::new();
                    let _ = file
                        .by_ref()
                        .take((remaining + 1) as u64)
                        .read_to_end(&mut bytes);
                    if bytes.len() > remaining {
                        bytes.truncate(remaining);
                        signals.truncated = true;
                        signals.warnings.push(format!(
                            "Project text scan stopped at the {MAX_SCANNED_TEXT_BYTES}-byte limit."
                        ));
                    }
                    text_bytes += bytes.len();
                    signals.content_digests.push(format!(
                        "{}:{}",
                        relative_original,
                        hash_parts(&[&String::from_utf8_lossy(&bytes)])
                    ));
                    let contents = String::from_utf8_lossy(&bytes).to_ascii_lowercase();
                    signals.terms.extend(tokenize(&contents));
                    searchable.push(' ');
                    searchable.push_str(&contents);
                } else {
                    signals.warnings.push(format!(
                        "Could not read recognized project file {relative_original}."
                    ));
                }
            }
            classify_evidence(&relative, &searchable, &mut signals);

            if file_type.is_dir() && depth < MAX_SCAN_DEPTH {
                pending.push((path, depth + 1));
            } else if file_type.is_dir() {
                signals.truncated = true;
                if !signals
                    .warnings
                    .iter()
                    .any(|warning| warning.starts_with("Project scan reached depth"))
                {
                    signals.warnings.push(format!(
                        "Project scan reached depth {MAX_SCAN_DEPTH}; some deeper folders were not inspected."
                    ));
                }
            }
        }
        if signals.paths.len() >= MAX_SCANNED_ENTRIES {
            break;
        }
    }
    signals
}

fn classify_evidence(relative: &str, searchable: &str, signals: &mut WorkspaceSignals) {
    let extension = Path::new(relative)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    if is_code_manifest(relative)
        || relative.starts_with("src/")
        || relative.starts_with("lib/")
        || relative.starts_with("app/")
        || matches!(
            extension,
            "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "java" | "kt" | "swift"
        )
    {
        push_evidence(&mut signals.code, relative);
    }
    if matches!(extension, "html" | "css" | "scss" | "tsx" | "jsx")
        || (relative == "package.json"
            && contains_any(
                searchable,
                &["\"react\"", "\"vue\"", "\"svelte\"", "\"next\""],
            ))
    {
        push_evidence(&mut signals.ui, relative);
    }
    let file_name = Path::new(relative)
        .file_name()
        .and_then(|value| value.to_str())
        .unwrap_or_default();
    if file_name.contains(".test.")
        || file_name.contains(".spec.")
        || relative.starts_with("tests/")
        || relative.starts_with("test/")
        || (relative == "package.json"
            && contains_any(searchable, &["\"vitest\"", "\"jest\"", "\"playwright\""]))
    {
        push_evidence(&mut signals.tests, relative);
    }
    if relative.contains("docker")
        || relative.starts_with(".github/workflows/")
        || matches!(
            file_name,
            "dockerfile" | "docker-compose.yml" | "docker-compose.yaml"
        )
    {
        push_evidence(&mut signals.deployment, relative);
    }
    if relative.starts_with(".github/workflows/") {
        push_evidence(&mut signals.automation, relative);
    }
}

fn push_evidence(evidence: &mut Vec<String>, value: &str) {
    if evidence.len() < 8 && !evidence.iter().any(|current| current == value) {
        evidence.push(value.to_string());
    }
}

fn should_read_text(relative: &str, file_name: &str) -> bool {
    is_code_manifest(relative)
        || matches!(
            file_name,
            "package.json"
                | "cargo.toml"
                | "pyproject.toml"
                | "requirements.txt"
                | "pubspec.yaml"
                | "docker-compose.yml"
                | "docker-compose.yaml"
        )
        || relative.starts_with(".github/workflows/")
}

fn workspace_fingerprint(signals: &WorkspaceSignals) -> String {
    let mut hasher = Sha256::new();
    for path in &signals.paths {
        hasher.update(path.as_bytes());
        hasher.update([0]);
    }
    for term in &signals.terms {
        hasher.update(term.as_bytes());
        hasher.update([0]);
    }
    for digest in &signals.content_digests {
        hasher.update(digest.as_bytes());
        hasher.update([0]);
    }
    format!("{:x}", hasher.finalize())
}

fn recommendation_fingerprint(
    project: &Project,
    preferences: Option<&ProjectRecommendationPreferences>,
    context: &ProjectRecommendationContext,
    signals: &WorkspaceSignals,
    bundled: &[BundledSkill],
    library: &[LibraryItem],
    agents: &[AgentLibraryEntry],
    roots: &[String],
) -> String {
    let mut parts = vec![
        RECOMMENDATION_RULE_VERSION.to_string(),
        project.id.clone(),
        project.workspace_path.clone(),
        serde_json::to_string(&preferences).unwrap_or_default(),
        serde_json::to_string(context).unwrap_or_default(),
        workspace_fingerprint(signals),
    ];
    parts.extend(roots.iter().cloned());
    parts.extend(bundled.iter().map(|item| {
        format!(
            "{}:{}:{}",
            item.name, item.fingerprint, item.installed_state
        )
    }));
    parts.extend(library.iter().map(|item| {
        format!(
            "{}:{}:{}:{}",
            item.id, item.fingerprint, item.project_state, item.valid
        )
    }));
    parts.extend(agents.iter().map(|item| {
        format!(
            "{}:{}:{}:{}",
            item.profile.id,
            item.profile.revision,
            item.source_fingerprint.as_deref().unwrap_or_default(),
            item.project_state
        )
    }));
    hash_parts(&parts.iter().map(String::as_str).collect::<Vec<_>>())
}

fn hash_parts(parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part.as_bytes());
        hasher.update([0]);
    }
    format!("{:x}", hasher.finalize())
}

fn ignored_directory(name: &str) -> bool {
    matches!(
        name,
        ".git"
            | ".ds_store"
            | ".agents"
            | ".codex"
            | ".claude"
            | ".cnerd"
            | "cnerd analysis"
            | "node_modules"
            | "target"
            | "dist"
            | "build"
            | "vendor"
            | ".next"
            | ".cache"
            | ".pnpm-store"
            | ".turbo"
            | ".vite"
            | ".dart_tool"
            | ".gradle"
            | ".venv"
            | "venv"
            | "pods"
            | "deriveddata"
            | "coverage"
            | "archive"
            | "archives"
    )
}

fn is_code_manifest(item: &str) -> bool {
    matches!(
        item,
        "package.json"
            | "cargo.toml"
            | "pyproject.toml"
            | "requirements.txt"
            | "go.mod"
            | "gemfile"
            | "pom.xml"
            | "build.gradle"
            | "pubspec.yaml"
            | "composer.json"
    ) || item.ends_with(".sln")
        || item.ends_with(".xcodeproj")
}

fn contains_any(value: &str, terms: &[&str]) -> bool {
    terms.iter().any(|term| value.contains(term))
}

fn tokenize(value: &str) -> BTreeSet<String> {
    value
        .split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|term| (3..=64).contains(&term.len()))
        .map(str::to_ascii_lowercase)
        .collect()
}

fn canonical_name(value: &str) -> String {
    value.trim().to_ascii_lowercase().replace([' ', '_'], "-")
}

fn keyword_overlap_score(team: &str, corpus: &str) -> i32 {
    team.split(|character: char| !character.is_ascii_alphanumeric())
        .filter(|word| word.len() >= 4)
        .filter(|word| corpus.contains(word))
        .count() as i32
        * 4
}

fn category_signal_score(team: &str, corpus: &str) -> i32 {
    const SIGNALS: &[(&[&str], &[&str])] = &[
        (&["patent", "invention"], &["patent", "invention", "claim"]),
        (
            &["finance", "financial"],
            &["finance", "budget", "invoice", "ledger"],
        ),
        (
            &["people", "hr", "human resources"],
            &["people", "employee", "hiring", "payroll"],
        ),
        (
            &["sales", "marketing"],
            &["sales", "marketing", "campaign", "revenue", "seo"],
        ),
        (
            &["customer success"],
            &["customer", "retention", "support", "success"],
        ),
        (
            &["business operations"],
            &["operations", "process", "procedure", "workflow"],
        ),
        (
            &["executive", "strategy"],
            &["strategy", "roadmap", "portfolio", "executive"],
        ),
    ];
    SIGNALS
        .iter()
        .filter(|(team_terms, _)| team_terms.iter().any(|term| team.contains(term)))
        .map(|(_, project_terms)| {
            project_terms
                .iter()
                .filter(|term| corpus.contains(**term))
                .count() as i32
                * 20
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn project(root: &Path, workspace_kind: &str) -> Project {
        Project {
            id: "project".to_string(),
            name: "Fixture".to_string(),
            workspace_path: root.to_string_lossy().to_string(),
            workspace_kind: workspace_kind.to_string(),
            branch: "local".to_string(),
            is_dirty: false,
            created_at: "now".to_string(),
            updated_at: "now".to_string(),
            default_provider_id: "codex".to_string(),
            setup_state: "setup-needed".to_string(),
            primary_agent_group_id: None,
            applied_agent_group_revision: None,
            applied_agent_group_snapshot: None,
            skill_scope_mode: "group".to_string(),
        }
    }

    fn group(id: &str, name: &str, category: &str) -> AgentGroup {
        AgentGroup {
            id: id.to_string(),
            slug: id.to_string(),
            name: name.to_string(),
            description: format!("A {name} team."),
            kind: "custom".to_string(),
            state: "active".to_string(),
            revision: 1,
            agents: vec![crate::core::AgentGroupAgent {
                source_kind: "library".to_string(),
                source_id: "lead".to_string(),
                name: "Lead".to_string(),
                description: String::new(),
                position: 0,
                is_default: true,
                available: true,
            }],
            skills: Vec::new(),
            valid: true,
            project_count: 0,
            software_delivery: id == crate::persistence::SOFTWARE_DEVELOPMENT_GROUP_ID,
            category: category.to_string(),
            portable_pack_id: None,
            pack_version: "1.0.0".to_string(),
            created_at: "now".to_string(),
            updated_at: "now".to_string(),
        }
    }

    fn bundled(name: &str, description: &str) -> BundledSkill {
        BundledSkill {
            name: name.to_string(),
            display_name: name.to_string(),
            description: description.to_string(),
            version: "1.0.0".to_string(),
            core: false,
            opt_in_only: false,
            fingerprint: format!("{name}-fingerprint"),
            license: "CNERD".to_string(),
            source: "bundled".to_string(),
            installed_state: "missing".to_string(),
            destination_path: format!(".agents/skills/{name}"),
        }
    }

    fn agent(id: &str, name: &str, description: &str, role: &str) -> AgentLibraryEntry {
        AgentLibraryEntry {
            profile: crate::core::AgentProfile {
                id: id.to_string(),
                project_id: "global".to_string(),
                role: role.to_string(),
                kind: "custom".to_string(),
                state: "active".to_string(),
                base_role: None,
                name: name.to_string(),
                description: description.to_string(),
                base_instructions: String::new(),
                additional_instructions: String::new(),
                instructions: description.to_string(),
                sandbox_mode: "read-only".to_string(),
                context_file_limit: 12,
                context_token_budget: 12_000,
                run_seconds: 300,
                tool_call_limit: 24,
                default_execution_target: crate::core::AgentExecutionTarget::default(),
                is_default: false,
                revision: 1,
                created_at: "now".to_string(),
                updated_at: "now".to_string(),
            },
            linked: false,
            project_state: "missing".to_string(),
            project_path: None,
            source_fingerprint: Some(format!("{id}-fingerprint")),
        }
    }

    #[test]
    fn incidental_examples_do_not_become_candidate_capabilities() {
        let input = candidate_capability_input(
            "find-skills",
            "Discover and install specialized skills.",
            "Examples can include frontend design, tests, or deployment.",
        );
        let (capabilities, explicit) = candidate_capabilities(&input);
        assert!(capabilities.is_empty());
        assert!(!explicit);

        let declared = candidate_capability_input(
            "frontend-review",
            "Review an interface.",
            "CNERD-capabilities: [frontend-development]",
        );
        let (capabilities, explicit) = candidate_capabilities(&declared);
        assert_eq!(
            capabilities,
            BTreeSet::from(["frontend-development".to_string()])
        );
        assert!(explicit);
    }

    #[test]
    fn docker_evidence_means_software_deployment_not_static_publishing() {
        let root = std::env::temp_dir().join(format!("cnerd-deployment-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        let mut signals = WorkspaceSignals::default();
        signals
            .deployment
            .push("scripts/runtime/Dockerfile".to_string());
        let context = resolve_project_context(&project(&root, "folder"), None, &signals);
        assert!(
            context
                .capabilities
                .contains(&"software-deployment".to_string())
        );
        assert!(
            !context
                .capabilities
                .contains(&"static-site-publishing".to_string())
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn generated_package_stores_are_not_project_scan_coverage_failures() {
        let root = std::env::temp_dir().join(format!("cnerd-pnpm-store-{}", Uuid::new_v4()));
        fs::create_dir_all(root.join(".pnpm-store/a/b/c/d/e")).expect("create generated fixture");
        fs::write(
            root.join("package.json"),
            r#"{"dependencies":{"react":"19"}}"#,
        )
        .expect("write manifest");
        let signals = inspect_workspace(&project(&root, "folder"));
        assert!(!signals.truncated);
        assert!(signals.warnings.is_empty());
        assert!(signals.ui.contains(&"package.json".to_string()));
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn recommends_software_for_a_code_workspace() {
        let root = std::env::temp_dir().join(format!("cnerd-recommendation-{}", Uuid::new_v4()));
        fs::create_dir_all(root.join("src")).expect("create fixture");
        fs::write(root.join("Cargo.toml"), "[package]\nname = \"fixture\"\n")
            .expect("write manifest");
        fs::write(root.join("index.html"), "<main>Fixture</main>").expect("write frontend shell");
        let groups = vec![
            group("finance", "Finance", "Finance"),
            group(
                "web-design",
                "Web Design & Marketing",
                "Web Design & Marketing",
            ),
            group(
                crate::persistence::SOFTWARE_DEVELOPMENT_GROUP_ID,
                "Software Development",
                "Software Development",
            ),
        ];

        assert_eq!(
            recommend_agent_group(&project(&root, "folder"), &groups).as_deref(),
            Some(crate::persistence::SOFTWARE_DEVELOPMENT_GROUP_ID)
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn leaves_the_group_recommendation_empty_without_positive_evidence() {
        let root =
            std::env::temp_dir().join(format!("cnerd-recommendation-no-signal-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        let groups = vec![group(
            crate::persistence::SOFTWARE_DEVELOPMENT_GROUP_ID,
            "Software Development",
            "Software Development",
        )];

        assert_eq!(
            recommend_agent_group(&project(&root, "folder"), &groups),
            None
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn omits_core_skills_that_the_project_already_has() {
        let root = std::env::temp_dir().join(format!("cnerd-project-assets-{}", Uuid::new_v4()));
        fs::create_dir_all(root.join("src/components")).expect("create fixture");
        fs::write(
            root.join("package.json"),
            r#"{"dependencies":{"react":"19"},"scripts":{"test":"vitest"}}"#,
        )
        .expect("write package");
        fs::write(
            root.join("src/components/App.tsx"),
            "export function App() {}",
        )
        .expect("write component");
        let mut skills = vec![
            bundled("operational-integrity", "Verify consequential operations."),
            bundled("understand-first", "Confirm intent before implementation."),
            bundled(
                "common-sense-ui",
                "Review user interfaces and accessibility.",
            ),
        ];
        for skill in &mut skills {
            skill.core = true;
        }

        let report = recommend_project_assets(
            &project(&root, "folder"),
            None,
            &skills,
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );

        assert!(report.skills.is_empty());
        assert!(report.general_practices.is_empty());
        assert_eq!(
            report
                .excluded
                .iter()
                .filter(|item| item.reason_code == "already-present")
                .count(),
            3
        );
        assert_eq!(report.project_fingerprint.len(), 64);
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn recommends_matching_existing_agents_and_omits_unrelated_ones() {
        let root =
            std::env::temp_dir().join(format!("cnerd-project-agent-assets-{}", Uuid::new_v4()));
        fs::create_dir_all(root.join("src/components")).expect("create fixture");
        fs::write(
            root.join("package.json"),
            r#"{"dependencies":{"react":"19"}}"#,
        )
        .expect("write package");
        fs::write(
            root.join("src/components/App.tsx"),
            "export function App() {}",
        )
        .expect("write component");
        let agents = vec![
            agent(
                "frontend-reviewer",
                "Frontend Reviewer",
                "Review UI accessibility and frontend quality.",
                "reviewer",
            ),
            agent(
                "finance-analyst",
                "Finance Analyst",
                "Analyze budgets and ledgers.",
                "analyst",
            ),
        ];

        let report = recommend_project_assets(
            &project(&root, "folder"),
            None,
            &[],
            &[],
            &agents,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );

        assert_eq!(report.agents.len(), 1);
        assert_eq!(report.agents[0].candidate_id, "frontend-reviewer");
        assert!(!report.agents[0].reason.is_empty());
        assert!(!report.agents[0].evidence.is_empty());
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn omits_installed_and_conflicting_skill_variants() {
        let root = std::env::temp_dir().join(format!("cnerd-project-conflicts-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        let mut installed = bundled("understand-first", "Confirm intent.");
        installed.installed_state = "exact".to_string();
        let library_item = |id: &str, fingerprint: &str| LibraryItem {
            id: id.to_string(),
            kind: "skill".to_string(),
            provider: "shared".to_string(),
            name: "release-review".to_string(),
            description: "Review release workflow".to_string(),
            fingerprint: fingerprint.to_string(),
            source_path: format!("/tmp/{id}"),
            source_locations: Vec::new(),
            scope: "global".to_string(),
            destination_path: ".agents/skills/release-review".to_string(),
            project_state: "missing".to_string(),
            content_preview: String::new(),
            preview_truncated: false,
            valid: true,
            file_count: 1,
            size_bytes: 1,
            variant_count: 2,
            bundle_files: Vec::new(),
            project_usages: Vec::new(),
        };
        let report = recommend_project_assets(
            &project(&root, "folder"),
            None,
            &[installed],
            &[library_item("one", "a"), library_item("two", "b")],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );

        assert!(report.skills.is_empty());
        assert_eq!(report.conflicts.len(), 1);
        assert_eq!(report.conflicts[0].name, "release-review");
        assert_eq!(report.conflicts[0].variants.len(), 2);
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn xray_purpose_excludes_generic_documentation_agents() {
        let root = std::env::temp_dir().join(format!("cnerd-xray-assets-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(
            root.join("AGENTS.md"),
            "Make focused, existing, reviewable changes for the user. Read project documentation.",
        )
        .expect("write generic guidance");
        fs::write(root.join("xray1.jpg"), b"synthetic fixture").expect("write fixture image");
        let candidates = vec![
            agent(
                "vetray",
                "VetRay Analyst",
                "Analyze veterinary radiographs and X-rays.",
                "analyst",
            ),
            agent(
                "excavation",
                "Excavation Project Manager",
                "Plan excavation documentation.",
                "manager",
            ),
            agent(
                "field",
                "Field Service Coordinator",
                "Coordinate field service documentation.",
                "coordinator",
            ),
            agent(
                "people",
                "People Research Agent",
                "People research and identity resolution.",
                "researcher",
            ),
            agent(
                "developer",
                "Senior Full-Stack Developer",
                "Build focused, reviewable software.",
                "developer",
            ),
        ];
        let preferences = ProjectRecommendationPreferences {
            purpose: "Analyze veterinary X-rays and radiographs".to_string(),
            ..ProjectRecommendationPreferences::default()
        };
        let report = recommend_project_assets(
            &project(&root, "folder"),
            Some(&preferences),
            &[],
            &[],
            &candidates,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert_eq!(report.agents.len(), 1);
        assert_eq!(report.agents[0].candidate_id, "vetray");
        assert!(
            report
                .excluded
                .iter()
                .any(|item| item.candidate_id == "excavation")
        );
        assert_eq!(report.context.provenance, "user-confirmed");
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn image_analysis_does_not_imply_image_generation() {
        let root = std::env::temp_dir().join(format!("cnerd-image-assets-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        let skill = bundled("imagegen", "Generate images and create illustrations.");
        let analysis = ProjectRecommendationPreferences {
            purpose: "Analyze veterinary radiographs".to_string(),
            ..ProjectRecommendationPreferences::default()
        };
        let mut generation = analysis.clone();
        generation.required_capabilities = vec!["image-generation".to_string()];
        let project = project(&root, "folder");
        let first = recommend_project_assets(
            &project,
            Some(&analysis),
            std::slice::from_ref(&skill),
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        let second = recommend_project_assets(
            &project,
            Some(&generation),
            &[skill],
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert!(first.skills.is_empty());
        assert_eq!(second.skills.len(), 1);
        assert_ne!(first.report_id, second.report_id);
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn output_and_integration_capabilities_require_explicit_project_needs() {
        let root = std::env::temp_dir().join(format!("cnerd-output-assets-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        let candidates = vec![
            bundled(
                "pdf-report",
                "Create PDF documents and generate PDF reports.",
            ),
            bundled(
                "openai-docs",
                "OpenAI API and OpenAI documentation support.",
            ),
            bundled("here-now", "Publish websites with static site hosting."),
        ];
        let project = project(&root, "folder");
        let base = ProjectRecommendationPreferences {
            purpose: "Analyze veterinary radiographs and share findings".to_string(),
            ..ProjectRecommendationPreferences::default()
        };
        let none = recommend_project_assets(
            &project,
            Some(&base),
            &candidates,
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert!(none.skills.is_empty());

        for (need, expected) in [("PDF report", "pdf-report"), ("static website", "here-now")] {
            let mut preferences = base.clone();
            preferences.requested_outputs = vec![need.to_string()];
            let report = recommend_project_assets(
                &project,
                Some(&preferences),
                &candidates,
                &[],
                &[],
                Vec::new(),
                Vec::new(),
                Vec::new(),
                false,
            );
            assert_eq!(report.skills.len(), 1);
            assert_eq!(report.skills[0].candidate_id, expected);
            assert_ne!(none.report_id, report.report_id);
        }

        let mut openai = base.clone();
        openai.required_capabilities = vec!["openai-integration".to_string()];
        let report = recommend_project_assets(
            &project,
            Some(&openai),
            &candidates,
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert_eq!(report.skills.len(), 1);
        assert_eq!(report.skills[0].candidate_id, "openai-docs");
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn specialized_candidates_still_match_their_real_domain() {
        let root = std::env::temp_dir().join(format!("cnerd-excavation-assets-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        let candidates = vec![
            agent(
                "excavation",
                "Excavation Project Manager",
                "Plan and coordinate excavation work.",
                "manager",
            ),
            agent(
                "field",
                "Field Service Coordinator",
                "Coordinate field service appointments.",
                "coordinator",
            ),
        ];
        let preferences = ProjectRecommendationPreferences {
            purpose: "Plan excavation work and coordinate the excavation project".to_string(),
            activity: "excavation".to_string(),
            ..ProjectRecommendationPreferences::default()
        };
        let report = recommend_project_assets(
            &project(&root, "folder"),
            Some(&preferences),
            &[],
            &[],
            &candidates,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert_eq!(report.agents.len(), 1);
        assert_eq!(report.agents[0].candidate_id, "excavation");
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn generic_overlap_negation_and_git_alone_do_not_establish_eligibility() {
        let root = std::env::temp_dir().join(format!("cnerd-sparse-assets-{}", Uuid::new_v4()));
        fs::create_dir_all(root.join(".git")).expect("create fixture");
        fs::write(
            root.join("AGENTS.md"),
            "Focused reviewable project documentation for users with intuitive guidance.",
        )
        .expect("write boilerplate");
        let candidates = vec![
            bundled("frontend", "Build user interfaces and frontend software."),
            bundled(
                "negative-image",
                "Do not generate images. Image generation is prohibited.",
            ),
        ];
        let sparse = recommend_project_assets(
            &project(&root, "git"),
            None,
            &candidates,
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert_eq!(sparse.status, "insufficient-context");
        assert!(sparse.skills.is_empty());

        let generation = ProjectRecommendationPreferences {
            purpose: "Create synthetic illustrations".to_string(),
            required_capabilities: vec!["image-generation".to_string()],
            ..ProjectRecommendationPreferences::default()
        };
        let report = recommend_project_assets(
            &project(&root, "git"),
            Some(&generation),
            &candidates,
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert!(
            report
                .skills
                .iter()
                .all(|item| item.candidate_id != "negative-image")
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn explicit_exclusion_vetoes_an_otherwise_matching_candidate() {
        let root = std::env::temp_dir().join(format!("cnerd-excluded-assets-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        let preferences = ProjectRecommendationPreferences {
            purpose: "Create synthetic images".to_string(),
            required_capabilities: vec!["image-generation".to_string()],
            excluded_capabilities: vec!["image-generation".to_string()],
            ..ProjectRecommendationPreferences::default()
        };
        let report = recommend_project_assets(
            &project(&root, "folder"),
            Some(&preferences),
            &[bundled(
                "imagegen",
                "Generate images and create illustrations.",
            )],
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert!(report.skills.is_empty());
        assert!(
            report
                .excluded
                .iter()
                .any(|item| item.reason_code == "explicitly-excluded"
                    || item.reason_code == "no-required-capability")
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn report_identity_is_stable_until_relevant_file_content_changes() {
        let root = std::env::temp_dir().join(format!("cnerd-report-identity-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        let manifest = root.join("package.json");
        fs::write(
            &manifest,
            r#"{"name":"alpha","dependencies":{"react":"19"}}"#,
        )
        .expect("write manifest");
        let project = project(&root, "folder");
        let first = recommend_project_assets(
            &project,
            None,
            &[],
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        let second = recommend_project_assets(
            &project,
            None,
            &[],
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert_eq!(first.report_id, second.report_id);
        fs::write(
            &manifest,
            r#"{"name":"omega","dependencies":{"react":"19"}}"#,
        )
        .expect("change manifest without changing the capability vocabulary");
        let changed = recommend_project_assets(
            &project,
            None,
            &[],
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert_ne!(first.report_id, changed.report_id);
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn native_scan_does_not_modify_or_execute_the_fixture_workspace() {
        let root = std::env::temp_dir().join(format!("cnerd-read-only-scan-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        fs::write(
            root.join("package.json"),
            r#"{"scripts":{"postinstall":"touch SHOULD_NOT_EXIST"}}"#,
        )
        .expect("write inert manifest");
        let before = fs::read(root.join("package.json")).expect("read before");
        let _ = recommend_project_assets(
            &project(&root, "folder"),
            None,
            &[],
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert_eq!(
            fs::read(root.join("package.json")).expect("read after"),
            before
        );
        assert!(!root.join("SHOULD_NOT_EXIST").exists());
        assert!(!root.join(".cnerd").exists());
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn incomplete_project_scans_report_entry_and_read_failures() {
        let root = std::env::temp_dir().join(format!("cnerd-bounded-scan-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        for index in 0..=MAX_SCANNED_ENTRIES {
            fs::write(root.join(format!("item-{index:04}.txt")), b"fixture")
                .expect("write bounded entry");
        }
        let bounded = recommend_project_assets(
            &project(&root, "folder"),
            None,
            &[],
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert!(bounded.project_scan_truncated);
        assert!(
            bounded
                .warnings
                .iter()
                .any(|warning| warning.contains("entry limit"))
        );

        let missing = root.join("missing");
        let unreadable = recommend_project_assets(
            &project(&missing, "folder"),
            None,
            &[],
            &[],
            &[],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert!(
            unreadable
                .warnings
                .iter()
                .any(|warning| warning.contains("Could not read project folder"))
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }

    #[test]
    fn every_existing_agent_attachment_state_is_excluded_from_add_recommendations() {
        let root = std::env::temp_dir().join(format!("cnerd-existing-agents-{}", Uuid::new_v4()));
        fs::create_dir_all(&root).expect("create fixture");
        let mut agents = ["exact", "linked", "modified", "update-available"]
            .into_iter()
            .map(|state| {
                let mut entry = agent(
                    state,
                    state,
                    "Analyze veterinary radiographs and X-rays.",
                    "analyst",
                );
                entry.project_state = state.to_string();
                entry
            })
            .collect::<Vec<_>>();
        agents.push(agent(
            "missing",
            "Missing specialist",
            "Analyze veterinary radiographs and X-rays.",
            "analyst",
        ));
        let preferences = ProjectRecommendationPreferences {
            purpose: "Analyze veterinary radiographs".to_string(),
            ..ProjectRecommendationPreferences::default()
        };
        let report = recommend_project_assets(
            &project(&root, "folder"),
            Some(&preferences),
            &[],
            &[],
            &agents,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            false,
        );
        assert_eq!(report.agents.len(), 1);
        assert_eq!(report.agents[0].candidate_id, "missing");
        assert_eq!(
            report
                .excluded
                .iter()
                .filter(|item| item.reason_code == "already-present")
                .count(),
            4
        );
        fs::remove_dir_all(root).expect("remove fixture");
    }
}
