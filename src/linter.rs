use serde::Serialize;

const ALLOWED_TYPES: &[&str] = &[
    "feat", "fix", "docs", "style", "refactor", "perf", "test", "build", "ci", "chore", "revert",
];

#[derive(Debug, Clone, Serialize)]
pub struct LintResult {
    pub valid: bool,
    pub header: String,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn lint_commit_message(raw: &str, max_header_len: usize) -> LintResult {
    let lines: Vec<&str> = raw
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect();

    let header = lines
        .first()
        .map(|s| s.trim().to_string())
        .unwrap_or_default();

    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    if header.is_empty() {
        errors.push("Commit message header cannot be empty.".to_string());
        return LintResult {
            valid: false,
            header,
            errors,
            warnings,
        };
    }

    if header.chars().count() > max_header_len {
        warnings.push(format!(
            "Header length is {} characters (recommended max: {}).",
            header.chars().count(),
            max_header_len
        ));
    }

    match header.split_once(": ") {
        None => {
            errors.push(
                "Header must follow `<type>[optional scope]: <description>` (missing `: ` separator)."
                    .to_string(),
            );
        }
        Some((prefix, description)) => {
            let clean_prefix = prefix.strip_suffix('!').unwrap_or(prefix);
            let commit_type = if let Some((ty, rest)) = clean_prefix.split_once('(') {
                if !rest.ends_with(')') || rest.len() < 2 {
                    errors.push(format!("Malformed scope in header prefix '{}'.", prefix));
                }
                ty
            } else {
                clean_prefix
            };

            if !ALLOWED_TYPES.contains(&commit_type) {
                errors.push(format!(
                    "Unknown commit type '{}'. Allowed types: {}.",
                    commit_type,
                    ALLOWED_TYPES.join(", ")
                ));
            }

            let desc = description.trim();
            if desc.is_empty() {
                errors.push("Commit description after `: ` cannot be empty.".to_string());
            } else if desc.ends_with('.') {
                warnings
                    .push("Commit description should not end with a trailing period.".to_string());
            }
        }
    }

    if lines.len() > 1 && !lines[1].trim().is_empty() {
        errors.push("There must be a blank line between the commit header and body.".to_string());
    }

    LintResult {
        valid: errors.is_empty(),
        header,
        errors,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_valid_conventional_commit() {
        let res = lint_commit_message("feat(auth)!: add JWT refresh tokens\n\nBody details.", 72);
        assert!(res.valid);
        assert!(res.errors.is_empty());
        assert!(res.warnings.is_empty());
    }

    #[test]
    fn rejects_invalid_type_and_missing_blank_line() {
        let res = lint_commit_message("update(ui): fix button.\nSecond line without blank", 72);
        assert!(!res.valid);
        assert_eq!(res.errors.len(), 2);
        assert_eq!(res.warnings.len(), 1);
    }
}
