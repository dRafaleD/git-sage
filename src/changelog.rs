use std::collections::BTreeMap;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct CommitRecord {
    pub hash: String,
    pub subject: String,
    pub date: String,
}

pub fn read_git_log(range: Option<&str>, limit: usize) -> Result<Vec<CommitRecord>, String> {
    let mut cmd = Command::new("git");
    cmd.args([
        "log",
        &format!("-n{}", limit),
        "--pretty=format:%h%x09%ad%x09%s",
        "--date=short",
    ]);
    if let Some(r) = range {
        cmd.arg(r);
    }

    let output = cmd
        .output()
        .map_err(|e| format!("Failed to execute git log: {}", e))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("git log failed: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut records = Vec::new();
    for line in stdout.lines() {
        let mut parts = line.splitn(3, '\t');
        if let (Some(hash), Some(date), Some(subject)) = (parts.next(), parts.next(), parts.next())
        {
            records.push(CommitRecord {
                hash: hash.to_string(),
                date: date.to_string(),
                subject: subject.to_string(),
            });
        }
    }
    Ok(records)
}

pub fn render_changelog(records: &[CommitRecord], title: &str) -> String {
    let mut sections: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();

    for rec in records {
        let (section, cleaned) = categorize_subject(&rec.subject);
        let entry = format!("- {} (`{}`, {})", cleaned, rec.hash, rec.date);
        sections.entry(section).or_default().push(entry);
    }

    let order = [
        ("Features", "### Features"),
        ("Bug Fixes", "### Bug Fixes"),
        ("Performance", "### Performance"),
        ("Refactoring", "### Refactoring"),
        ("Documentation", "### Documentation"),
        ("Tests", "### Tests"),
        ("CI & Build", "### CI & Build"),
        ("Other Changes", "### Other Changes"),
    ];

    let mut out = format!("## {}\n\n", title);
    for (key, heading) in order {
        if let Some(items) = sections.get(key) {
            out.push_str(heading);
            out.push('\n');
            for item in items {
                out.push_str(item);
                out.push('\n');
            }
            out.push('\n');
        }
    }
    out
}

fn categorize_subject(subject: &str) -> (&'static str, String) {
    if let Some((prefix, desc)) = subject.split_once(": ") {
        let clean = prefix.strip_suffix('!').unwrap_or(prefix);
        let (ty, scope) = match clean.split_once('(') {
            Some((t, rest)) => (t, rest.strip_suffix(')')),
            None => (clean, None),
        };
        let section = match ty {
            "feat" => "Features",
            "fix" => "Bug Fixes",
            "perf" => "Performance",
            "refactor" => "Refactoring",
            "docs" => "Documentation",
            "test" => "Tests",
            "ci" | "build" => "CI & Build",
            _ => "Other Changes",
        };
        let formatted = match scope {
            Some(s) if !s.is_empty() => format!("**{}:** {}", s, desc.trim()),
            _ => desc.trim().to_string(),
        };
        (section, formatted)
    } else {
        ("Other Changes", subject.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_commits_into_markdown_sections() {
        let commits = vec![
            CommitRecord {
                hash: "abc1234".into(),
                date: "2026-12-01".into(),
                subject: "feat(cli): add changelog command".into(),
            },
            CommitRecord {
                hash: "def5678".into(),
                date: "2026-12-01".into(),
                subject: "fix(parser): handle empty lines".into(),
            },
        ];
        let md = render_changelog(&commits, "Unreleased");
        assert!(md.contains("### Features"));
        assert!(md.contains("**cli:** add changelog command"));
        assert!(md.contains("### Bug Fixes"));
        assert!(md.contains("**parser:** handle empty lines"));
    }
}
