use crate::git::{FileDiff, FileStatus};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap};

#[derive(Debug, Clone, Serialize)]
pub struct CommitAnalysis {
    pub commit_type: String,
    pub scope: Option<String>,
    pub breaking: bool,
    pub subject: String,
    pub header: String,
    pub body_bullets: Vec<String>,
    pub full_message: String,
    pub total_files: usize,
    pub total_insertions: usize,
    pub total_deletions: usize,
    pub categories: BTreeMap<String, Vec<String>>,
}

pub fn analyze_diff(files: &[FileDiff]) -> CommitAnalysis {
    let total_files = files.len();
    let total_insertions: usize = files.iter().map(|f| f.insertions).sum();
    let total_deletions: usize = files.iter().map(|f| f.deletions).sum();

    let commit_type = infer_commit_type(files);
    let scope = infer_scope(files);
    let breaking = detect_breaking_change(files);
    let subject = build_subject(&commit_type, scope.as_deref(), files);

    let scope_part = scope
        .as_ref()
        .map(|s| format!("({})", s))
        .unwrap_or_default();
    let bang = if breaking { "!" } else { "" };
    let header = format!("{}{}{}: {}", commit_type, scope_part, bang, subject);

    let mut body_bullets = Vec::new();
    let mut categories: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for f in files {
        let cat = classify_file(&f.path);
        let status_verb = match f.status {
            FileStatus::Added => "Add",
            FileStatus::Modified => "Update",
            FileStatus::Deleted => "Remove",
            FileStatus::Renamed => "Rename",
        };
        let symbols = extract_changed_symbols(f);
        let detail = if symbols.is_empty() {
            format!(
                "{} `{}` (+{}/-{})",
                status_verb, f.path, f.insertions, f.deletions
            )
        } else {
            format!(
                "{} `{}` ({}; +{}/-{})",
                status_verb,
                f.path,
                symbols.join(", "),
                f.insertions,
                f.deletions
            )
        };
        categories
            .entry(cat.to_string())
            .or_default()
            .push(detail.clone());
        body_bullets.push(format!("- {}", detail));
    }

    let mut full_message = header.clone();
    if !body_bullets.is_empty() {
        full_message.push_str("\n\n");
        full_message.push_str(&body_bullets.join("\n"));
    }
    if breaking {
        full_message
            .push_str("\n\nBREAKING CHANGE: Public API or configuration signature modified.");
    }

    CommitAnalysis {
        commit_type,
        scope,
        breaking,
        subject,
        header,
        body_bullets,
        full_message,
        total_files,
        total_insertions,
        total_deletions,
        categories,
    }
}

pub fn render_pr_markdown(analysis: &CommitAnalysis, branch: Option<&str>) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", analysis.header));

    if let Some(b) = branch {
        out.push_str(&format!("**Branch:** `{}`  \n", b));
    }
    out.push_str(&format!(
        "**Diff Stats:** {} file(s) changed, `+{} / -{}` lines\n\n",
        analysis.total_files, analysis.total_insertions, analysis.total_deletions
    ));

    out.push_str("## Summary\n\n");
    out.push_str(&format!(
        "This PR introduces `{}` changes{}.\n\n",
        analysis.commit_type,
        analysis
            .scope
            .as_ref()
            .map(|s| format!(" scoped to `{}`", s))
            .unwrap_or_default()
    ));

    out.push_str("## Changes by Category\n\n");
    for (category, items) in &analysis.categories {
        out.push_str(&format!("### {}\n", category));
        for item in items {
            out.push_str(&format!("- {}\n", item));
        }
        out.push('\n');
    }

    if analysis.breaking {
        out.push_str("## Breaking Changes\n\n");
        out.push_str("- Review removed or modified public interfaces before merging.\n\n");
    }

    out.push_str("## Test Plan\n\n");
    out.push_str("- [ ] Unit tests pass (`cargo test` / project test suite)\n");
    out.push_str("- [ ] Linter and formatting checks pass\n");
    out.push_str("- [ ] Manual verification completed\n");

    out
}

fn infer_commit_type(files: &[FileDiff]) -> String {
    if files.is_empty() {
        return "chore".to_string();
    }

    if files.iter().all(|f| is_doc_file(&f.path)) {
        return "docs".to_string();
    }
    if files.iter().all(|f| is_test_file(&f.path)) {
        return "test".to_string();
    }
    if files.iter().all(|f| is_ci_file(&f.path)) {
        return "ci".to_string();
    }
    if files.iter().all(|f| is_build_file(&f.path)) {
        return "build".to_string();
    }

    let mut fix_score = 0usize;
    let mut feat_score = 0usize;
    let mut refactor_score = 0usize;

    for f in files {
        if f.status == FileStatus::Added && is_code_file(&f.path) {
            feat_score += 3;
        }
        if f.status == FileStatus::Renamed {
            refactor_score += 2;
        }
        for line in &f.added_lines {
            let lower = line.to_lowercase();
            if lower.contains("fix")
                || lower.contains("bug")
                || lower.contains("err(")
                || lower.contains("error")
                || lower.contains("panic")
                || lower.contains("fallback")
            {
                fix_score += 1;
            }
            if lower.contains("pub fn ")
                || lower.contains("export function ")
                || lower.contains("def ")
                || lower.contains("func ")
                || lower.contains("struct ")
            {
                feat_score += 2;
            }
        }
        if f.deletions > 0 && f.insertions > 0 && f.status == FileStatus::Modified {
            let ratio = f.insertions as f64 / f.deletions as f64;
            if (0.7..=1.3).contains(&ratio) && f.insertions > 10 {
                refactor_score += 2;
            }
        }
    }

    if feat_score >= fix_score && feat_score >= refactor_score && feat_score > 0 {
        "feat".to_string()
    } else if fix_score >= refactor_score && fix_score > 0 {
        "fix".to_string()
    } else if refactor_score > 0 {
        "refactor".to_string()
    } else {
        "chore".to_string()
    }
}

fn infer_scope(files: &[FileDiff]) -> Option<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();

    for f in files {
        let parts: Vec<&str> = f.path.split('/').collect();
        let candidate = if parts.len() >= 3 && matches!(parts[0], "src" | "lib" | "pkg" | "app") {
            parts[1]
        } else if parts.len() >= 2 && parts[0] != "src" {
            parts[0]
        } else if let Some(stem) = parts.last().and_then(|p| p.split('.').next()) {
            stem
        } else {
            continue;
        };

        let cleaned = candidate.trim_start_matches('.');
        if !cleaned.is_empty() && cleaned != "main" && cleaned != "index" && cleaned != "mod" {
            *counts.entry(cleaned.to_lowercase()).or_insert(0) += 1;
        }
    }

    counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(scope, _)| scope)
}

fn detect_breaking_change(files: &[FileDiff]) -> bool {
    for f in files {
        for line in &f.added_lines {
            if line.contains("BREAKING CHANGE") {
                return true;
            }
        }
        for line in &f.removed_lines {
            let trimmed = line.trim();
            if trimmed.starts_with("pub fn ") || trimmed.starts_with("export function ") {
                let sig_name = trimmed.split('(').next().unwrap_or("");
                let still_exists = f
                    .added_lines
                    .iter()
                    .any(|added| added.trim().starts_with(sig_name));
                if !still_exists {
                    return true;
                }
            }
        }
    }
    false
}

fn build_subject(commit_type: &str, scope: Option<&str>, files: &[FileDiff]) -> String {
    if files.len() == 1 {
        let f = &files[0];
        let verb = match f.status {
            FileStatus::Added => "add",
            FileStatus::Deleted => "remove",
            FileStatus::Renamed => "rename",
            FileStatus::Modified => match commit_type {
                "fix" => "resolve issue in",
                "refactor" => "simplify",
                "docs" => "update documentation in",
                _ => "update",
            },
        };
        return format!("{} {}", verb, f.path);
    }

    let action = match commit_type {
        "feat" => "implement new functionality",
        "fix" => "fix issues",
        "docs" => "update documentation",
        "test" => "add and update tests",
        "ci" => "update CI workflows",
        "build" => "update dependencies and build config",
        "refactor" => "refactor implementation",
        _ => "update project files",
    };

    match scope {
        Some(s) => format!("{} in {} ({} files)", action, s, files.len()),
        None => format!("{} across {} files", action, files.len()),
    }
}

fn extract_changed_symbols(file: &FileDiff) -> Vec<String> {
    let mut symbols = Vec::new();
    for line in &file.added_lines {
        let trimmed = line.trim();
        for prefix in [
            "pub fn ",
            "fn ",
            "pub struct ",
            "struct ",
            "def ",
            "func ",
            "function ",
        ] {
            if let Some(rest) = trimmed.strip_prefix(prefix) {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() && !symbols.contains(&name) && symbols.len() < 4 {
                    symbols.push(name);
                }
            }
        }
    }
    symbols
}

fn classify_file(path: &str) -> &'static str {
    if is_doc_file(path) {
        "Documentation"
    } else if is_test_file(path) {
        "Tests"
    } else if is_ci_file(path) {
        "CI / Automation"
    } else if is_build_file(path) {
        "Build & Dependencies"
    } else {
        "Core Code"
    }
}

fn is_doc_file(path: &str) -> bool {
    let lower = path.to_lowercase();
    lower.ends_with(".md") || lower.ends_with(".txt") || lower.starts_with("docs/")
}

fn is_test_file(path: &str) -> bool {
    let lower = path.to_lowercase();
    lower.contains("test") || lower.contains("spec")
}

fn is_ci_file(path: &str) -> bool {
    path.starts_with(".github/") || path.contains("gitlab-ci") || path.contains("Jenkinsfile")
}

fn is_build_file(path: &str) -> bool {
    matches!(
        path,
        "Cargo.toml"
            | "Cargo.lock"
            | "package.json"
            | "package-lock.json"
            | "go.mod"
            | "go.sum"
            | "Makefile"
            | "Dockerfile"
    )
}

fn is_code_file(path: &str) -> bool {
    !is_doc_file(path) && !is_ci_file(path) && !is_build_file(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::parse_unified_diff;

    #[test]
    fn infers_docs_commit_type() {
        let diff = r#"diff --git a/README.md b/README.md
--- a/README.md
+++ b/README.md
@@ -1 +1 @@
-Old
+New
"#;
        let files = parse_unified_diff(diff);
        let analysis = analyze_diff(&files);
        assert_eq!(analysis.commit_type, "docs");
        assert!(analysis.header.starts_with("docs"));
    }

    #[test]
    fn infers_feat_and_scope_for_new_module() {
        let diff = r#"diff --git a/src/auth/jwt.rs b/src/auth/jwt.rs
new file mode 100644
--- /dev/null
+++ b/src/auth/jwt.rs
@@ -0,0 +1,3 @@
+pub fn sign_token() -> String {
+    String::new()
+}
"#;
        let files = parse_unified_diff(diff);
        let analysis = analyze_diff(&files);
        assert_eq!(analysis.commit_type, "feat");
        assert_eq!(analysis.scope.as_deref(), Some("auth"));
        assert!(analysis.full_message.contains("sign_token"));
    }
}
