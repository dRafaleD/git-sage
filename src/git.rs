use serde::Serialize;
use std::process::Command;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed,
}

#[derive(Debug, Clone, Serialize)]
pub struct FileDiff {
    pub path: String,
    pub status: FileStatus,
    pub insertions: usize,
    pub deletions: usize,
    pub hunk_contexts: Vec<String>,
    pub added_lines: Vec<String>,
    pub removed_lines: Vec<String>,
}

pub fn get_diff(staged: bool, range: Option<&str>) -> Result<String, String> {
    let mut cmd = Command::new("git");
    cmd.args(["diff", "--no-color", "--unified=1"]);

    if let Some(r) = range {
        cmd.arg(r);
    } else if staged {
        cmd.arg("--cached");
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to execute git: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git diff failed: {}", stderr.trim()));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn get_current_branch() -> Option<String> {
    let output = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .output()
        .ok()?;
    if output.status.success() {
        let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !branch.is_empty() {
            return Some(branch);
        }
    }
    None
}

pub fn run_git_commit(message: &str) -> Result<String, String> {
    let output = Command::new("git")
        .args(["commit", "-m", message])
        .output()
        .map_err(|e| format!("Failed to execute git commit: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git commit failed: {}", stderr.trim()));
    }

    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn parse_unified_diff(diff: &str) -> Vec<FileDiff> {
    let mut files: Vec<FileDiff> = Vec::new();
    let mut current: Option<FileDiff> = None;

    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("diff --git ") {
            if let Some(f) = current.take() {
                files.push(f);
            }
            let path = extract_b_path(rest);
            current = Some(FileDiff {
                path,
                status: FileStatus::Modified,
                insertions: 0,
                deletions: 0,
                hunk_contexts: Vec::new(),
                added_lines: Vec::new(),
                removed_lines: Vec::new(),
            });
            continue;
        }

        let Some(file) = current.as_mut() else {
            continue;
        };

        if line.starts_with("new file mode") {
            file.status = FileStatus::Added;
        } else if line.starts_with("deleted file mode") {
            file.status = FileStatus::Deleted;
        } else if line.starts_with("rename from ") {
            file.status = FileStatus::Renamed;
        } else if let Some(rest) = line.strip_prefix("@@ ") {
            if let Some((_, ctx)) = rest.split_once("@@") {
                let ctx = ctx.trim();
                if !ctx.is_empty() && !file.hunk_contexts.contains(&ctx.to_string()) {
                    file.hunk_contexts.push(ctx.to_string());
                }
            }
        } else if line.starts_with('+') && !line.starts_with("+++") {
            file.insertions += 1;
            file.added_lines.push(line[1..].to_string());
        } else if line.starts_with('-') && !line.starts_with("---") {
            file.deletions += 1;
            file.removed_lines.push(line[1..].to_string());
        }
    }

    if let Some(f) = current {
        files.push(f);
    }

    files
}

fn extract_b_path(header_rest: &str) -> String {
    if let Some(idx) = header_rest.rfind(" b/") {
        return header_rest[idx + 3..].trim().to_string();
    }
    header_rest
        .split_whitespace()
        .last()
        .unwrap_or("unknown")
        .trim_start_matches("b/")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_added_and_modified_files() {
        let diff = r#"diff --git a/src/auth.rs b/src/auth.rs
new file mode 100644
--- /dev/null
+++ b/src/auth.rs
@@ -0,0 +1,3 @@
+pub fn verify_token(token: &str) -> bool {
+    !token.is_empty()
+}
diff --git a/README.md b/README.md
--- a/README.md
+++ b/README.md
@@ -1,2 +1,2 @@
-# Old Title
+# New Title
"#;
        let parsed = parse_unified_diff(diff);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].path, "src/auth.rs");
        assert_eq!(parsed[0].status, FileStatus::Added);
        assert_eq!(parsed[0].insertions, 3);
        assert_eq!(parsed[1].path, "README.md");
        assert_eq!(parsed[1].status, FileStatus::Modified);
        assert_eq!(parsed[1].insertions, 1);
        assert_eq!(parsed[1].deletions, 1);
    }
}
