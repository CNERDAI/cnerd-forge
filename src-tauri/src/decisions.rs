pub const ACTIVE: &str = "active";
pub const ARCHIVED: &str = "archived";
pub const MAX_SUMMARY_CHARACTERS: usize = 320;

const CATEGORIES: &[&str] = &["constraint", "architecture", "convention", "preference"];

pub fn normalize(category: &str, summary: &str) -> Result<(String, String), String> {
    let category = category.trim().to_lowercase();
    if !CATEGORIES.contains(&category.as_str()) {
        return Err("Choose constraint, architecture, convention, or preference.".to_string());
    }
    let summary = summary.split_whitespace().collect::<Vec<_>>().join(" ");
    let characters = summary.chars().count();
    if characters < 3 {
        return Err("Describe the decision in at least 3 characters.".to_string());
    }
    if characters > MAX_SUMMARY_CHARACTERS {
        return Err(format!(
            "Keep project decisions under {MAX_SUMMARY_CHARACTERS} characters."
        ));
    }
    Ok((category, summary))
}

pub fn validate_state(state: &str) -> Result<&str, String> {
    match state {
        ACTIVE | ARCHIVED => Ok(state),
        _ => Err("A project decision can only be active or archived.".to_string()),
    }
}

pub fn category_priority(category: &str) -> i64 {
    match category {
        "constraint" => 24,
        "architecture" => 12,
        "convention" => 8,
        "preference" => 4,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_compact_user_authored_decisions() {
        let (category, summary) = normalize(
            " Architecture ",
            "  Keep provider payloads\n inside adapter boundaries.  ",
        )
        .expect("valid decision");
        assert_eq!(category, "architecture");
        assert_eq!(summary, "Keep provider payloads inside adapter boundaries.");
    }

    #[test]
    fn rejects_unknown_categories_and_oversized_decisions() {
        assert!(normalize("idea", "Use a local database").is_err());
        assert!(normalize("constraint", &"x".repeat(321)).is_err());
    }
}
