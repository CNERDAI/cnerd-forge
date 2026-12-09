use std::collections::HashSet;

use crate::core::{AvailableSkillSnapshot, SkillSuggestion};

const STOP_WORDS: &[&str] = &[
    "about", "after", "again", "also", "and", "are", "before", "build", "can", "create", "does",
    "for", "from", "have", "help", "into", "make", "need", "please", "should", "that", "the",
    "this", "use", "using", "want", "what", "when", "with", "would",
];

const ALIGNMENT_SIGNALS: &[&str] = &[
    "give me your thoughts",
    "what are your thoughts",
    "tell me your thoughts",
    "thoughts first",
    "give me your thinking",
    "tell me your thinking",
    "tell me what you think",
    "just tell me what you think",
    "before moving forward",
    "before we move forward",
    "before planning",
    "before you plan",
    "confirm you understand",
    "do you understand",
    "how do you understand",
    "what is your understanding",
    "what's your understanding",
    "don't code",
    "dont code",
    "do not code",
    "no coding",
    "without coding",
    "don't implement",
    "dont implement",
    "do not implement",
    "verify the goal",
    "verify our goal",
    "check the goal",
    "check our goal",
    "confirm the goal",
    "goal checkpoint",
    "goal alignment",
    "are we still aligned",
];

pub fn suggest(prompt: &str, skills: &[AvailableSkillSnapshot]) -> Vec<SkillSuggestion> {
    let prompt_words = words(prompt);
    if prompt_words.is_empty() {
        return Vec::new();
    }
    let normalized = prompt.to_lowercase();
    let prompt_terms = normalized
        .split(|character: char| !character.is_alphanumeric())
        .filter(|term| !term.is_empty())
        .collect::<HashSet<_>>();
    let alignment_requested = requests_alignment(prompt);
    let mut scored = skills
        .iter()
        .filter_map(|skill| {
            let name_words = words(&skill.name.replace('-', " "));
            let description_words = words(&skill.description);
            let mut score = name_words.intersection(&prompt_words).count() * 4;
            score += description_words.intersection(&prompt_words).count();
            if skill.name == "common-sense-ui"
                && [
                    "ui",
                    "ux",
                    "interface",
                    "layout",
                    "responsive",
                    "composer",
                    "panel",
                ]
                .iter()
                .any(|word| prompt_terms.contains(word))
            {
                score += 6;
            }
            if skill.name == "loopy"
                && ["loop", "recurring", "repeatable", "monitor", "cadence"]
                    .iter()
                    .any(|word| prompt_terms.contains(word))
            {
                score += 6;
            }
            if skill.name == "understand-first" && alignment_requested {
                score += 8;
            }
            (score >= 4).then_some((score, skill))
        })
        .collect::<Vec<_>>();
    scored.sort_by(|(left_score, left), (right_score, right)| {
        right_score
            .cmp(left_score)
            .then_with(|| left.name.cmp(&right.name))
    });
    scored
        .into_iter()
        .take(2)
        .map(|(_, skill)| SkillSuggestion {
            name: skill.name.clone(),
            description: skill.description.clone(),
            source: skill.source.clone(),
            automatic: true,
        })
        .collect()
}

pub fn requests_alignment(prompt: &str) -> bool {
    let normalized = prompt.to_lowercase();
    ALIGNMENT_SIGNALS
        .iter()
        .any(|signal| normalized.contains(signal))
}

pub fn manual_mentions(prompt: &str, skills: &[AvailableSkillSnapshot]) -> Vec<String> {
    let mut names = skills
        .iter()
        .filter(|skill| {
            prompt
                .split(|character: char| {
                    character.is_whitespace() || ",.;:()[]{}".contains(character)
                })
                .any(|part| {
                    crate::skill_catalog::normalize_skill_name(part.trim_start_matches(['@', '$']))
                        == crate::skill_catalog::normalize_skill_name(&skill.name)
                })
        })
        .map(|skill| {
            if skill.name == "operation-integrity"
                && skills
                    .iter()
                    .any(|candidate| candidate.name == "operational-integrity")
            {
                "operational-integrity".to_string()
            } else {
                skill.name.clone()
            }
        })
        .collect::<Vec<_>>();
    names.sort();
    names.dedup();
    names
}

pub fn assemble_prompt(raw_prompt: &str, applied_skills: &[String]) -> String {
    if applied_skills.is_empty() {
        return raw_prompt.to_string();
    }
    let instruction = applied_skills
        .iter()
        .map(|skill| format!("${skill}"))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{raw_prompt}\n\nUse the following available skill{} for this request: {instruction}.",
        if applied_skills.len() == 1 { "" } else { "s" }
    )
}

fn words(value: &str) -> HashSet<String> {
    value
        .split(|character: char| !character.is_alphanumeric())
        .map(str::to_lowercase)
        .filter(|word| word.len() >= 3 && !STOP_WORDS.contains(&word.as_str()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, description: &str) -> AvailableSkillSnapshot {
        AvailableSkillSnapshot {
            name: name.into(),
            description: description.into(),
            version: "1".into(),
            fingerprint: "x".into(),
            source: "test".into(),
        }
    }

    #[test]
    fn retired_integrity_mentions_select_the_canonical_skill_once() {
        let skills = vec![
            skill("operational-integrity", "Verify operations"),
            skill("operation-integrity", "Old project copy"),
        ];
        assert_eq!(
            manual_mentions(
                "Use $operation-integrity and @operational-integrity",
                &skills
            ),
            vec!["operational-integrity"]
        );
    }

    #[test]
    fn suggests_only_strong_matches_and_caps_at_two() {
        let skills = vec![
            skill(
                "common-sense-ui",
                "UI layout and responsive interface quality",
            ),
            skill("loopy", "Repeatable monitoring loops"),
            skill("unrelated", "Music playlists"),
        ];
        let result = suggest("Fix this responsive UI panel layout", &skills);
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].name, "common-sense-ui");
    }

    #[test]
    fn manual_mentions_and_assembly_are_explicit() {
        let skills = vec![skill("common-sense-ui", "UI guidance")];
        assert_eq!(
            manual_mentions("Use @common-sense-ui please", &skills),
            vec!["common-sense-ui"]
        );
        assert!(
            assemble_prompt("Fix it", &["common-sense-ui".into()]).contains("$common-sense-ui")
        );
    }

    #[test]
    fn suggests_understand_first_for_explicit_alignment_gate() {
        let skills = vec![
            skill(
                "common-sense-ui",
                "UI layout and responsive interface quality",
            ),
            skill(
                "understand-first",
                "Intent alignment before planning or implementation",
            ),
        ];
        let result = suggest(
            "Give me your thoughts on this responsive UI before moving forward. Do not code yet.",
            &skills,
        );
        assert_eq!(result.len(), 2);
        assert!(result.iter().any(|skill| skill.name == "understand-first"));
        assert!(result.iter().any(|skill| skill.name == "common-sense-ui"));
        let checkpoint = suggest(
            "Check our goal and confirm that we are still aligned before continuing.",
            &skills,
        );
        assert_eq!(checkpoint.len(), 1);
        assert_eq!(checkpoint[0].name, "understand-first");
        assert!(!requests_alignment("Implement the approved change now."));
    }
}
