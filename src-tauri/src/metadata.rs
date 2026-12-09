//! Shared supported frontmatter scalar parsing for project and library definitions.
pub(crate) fn frontmatter_value(contents: &str, key: &str) -> Option<String> {
    let lines = contents.lines().collect::<Vec<_>>();
    if lines.first()?.trim() != "---" {
        return None;
    }
    for (index, line) in lines.iter().enumerate().skip(1) {
        if line.trim() == "---" {
            break;
        }
        let Some((candidate, value)) = line.split_once(':') else {
            continue;
        };
        if candidate.trim() == key {
            let value = value.trim();
            let block_style = match value {
                ">" | ">-" | ">+" => Some('>'),
                "|" | "|-" | "|+" => Some('|'),
                _ => None,
            };
            if let Some(block_style) = block_style {
                let block = lines[index + 1..]
                    .iter()
                    .take_while(|line| {
                        line.trim().is_empty() || line.starts_with(' ') || line.starts_with('\t')
                    })
                    .map(|line| line.trim())
                    .filter(|line| !line.is_empty())
                    .collect::<Vec<_>>();
                if !block.is_empty() {
                    return Some(if block_style == '>' {
                        block.join(" ")
                    } else {
                        block.join("\n")
                    });
                }
            }
            return strip_quoted(value).or_else(|| (!value.is_empty()).then(|| value.to_string()));
        }
    }
    None
}

fn strip_quoted(value: &str) -> Option<String> {
    for quote in ['"', '\''] {
        if value.starts_with(quote) && value.ends_with(quote) && value.len() >= 2 {
            return Some(value[1..value.len() - 1].trim().to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn folded_and_literal_scalar_variants_share_consumer_behavior() {
        for style in [">", ">-", ">+", "|", "|-", "|+"] {
            let content = format!(
                "---\nname: example\ndescription: {style}\n  first line\n  second line\n---\nBody"
            );
            let expected = if style.starts_with('>') {
                "first line second line"
            } else {
                "first line\nsecond line"
            };
            assert_eq!(
                frontmatter_value(&content, "description").as_deref(),
                Some(expected)
            );
            assert_eq!(
                crate::skill_library::frontmatter_value(&content, "description"),
                frontmatter_value(&content, "description")
            );
        }
    }
    #[test]
    fn scalar_quotes_and_frontmatter_boundary_are_preserved() {
        assert_eq!(
            frontmatter_value("---\nname: 'quoted name'\n---\nname: wrong", "name").as_deref(),
            Some("quoted name")
        );
        assert_eq!(
            frontmatter_value("---\nother: value\n---\nname: wrong", "name"),
            None
        );
        assert_eq!(
            frontmatter_value("not frontmatter\nname: wrong", "name"),
            None
        );
    }
}
