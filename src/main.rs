mod analyzer;
mod changelog;
mod git;
mod linter;

use analyzer::{analyze_diff, render_pr_markdown};
use changelog::{read_git_log, render_changelog};
use clap::{Parser, Subcommand};
use colored::*;
use git::{get_current_branch, get_diff, parse_unified_diff, run_git_commit};
use linter::lint_commit_message;
use std::fs;
use std::io::{self, Read};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(
    name = "git-sage",
    version,
    about = "Analyze local git diffs to generate Conventional Commit messages and PR descriptions"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Generate a Conventional Commit message from git diff
    Commit {
        /// Analyze unstaged working tree changes instead of staged changes
        #[arg(long)]
        unstaged: bool,

        /// Analyze a specific git revision range (e.g. main..HEAD)
        #[arg(short, long)]
        range: Option<String>,

        /// Read unified diff from standard input instead of running git
        #[arg(long)]
        stdin: bool,

        /// Output machine-readable JSON
        #[arg(long)]
        json: bool,

        /// Immediately run `git commit -m` with the generated message
        #[arg(long)]
        apply: bool,
    },

    /// Generate a Markdown Pull Request description
    Pr {
        /// Analyze a specific git revision range (e.g. main..HEAD)
        #[arg(short, long)]
        range: Option<String>,

        /// Compare against unstaged changes instead of staged changes when no range is given
        #[arg(long)]
        unstaged: bool,

        /// Read unified diff from standard input instead of running git
        #[arg(long)]
        stdin: bool,

        /// Output machine-readable JSON
        #[arg(long)]
        json: bool,
    },

    /// Show a quick categorized breakdown of current changes
    Stats {
        /// Analyze unstaged changes instead of staged changes
        #[arg(long)]
        unstaged: bool,

        /// Analyze a specific git revision range
        #[arg(short, long)]
        range: Option<String>,
    },

    /// Validate a commit message against Conventional Commits 1.0.0
    Lint {
        /// Commit message string to validate
        message: Option<String>,

        /// Read commit message from a file (e.g. .git/COMMIT_EDITMSG in a commit-msg hook)
        #[arg(short, long)]
        file: Option<PathBuf>,

        /// Maximum recommended header length
        #[arg(long, default_value_t = 72)]
        max_length: usize,

        /// Output machine-readable JSON
        #[arg(long)]
        json: bool,
    },

    /// Generate a Markdown CHANGELOG section from git log history
    Changelog {
        /// Optional git revision range (e.g. v0.1.0..HEAD)
        #[arg(short, long)]
        range: Option<String>,

        /// Maximum number of commits to include
        #[arg(short = 'n', long, default_value_t = 50)]
        limit: usize,

        /// Heading title for the changelog section
        #[arg(short, long, default_value = "Unreleased")]
        title: String,
    },
}

fn read_diff_source(stdin: bool, staged: bool, range: Option<&str>) -> Result<String, String> {
    if stdin {
        let mut buf = String::new();
        io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("Failed to read diff from stdin: {}", e))?;
        Ok(buf)
    } else {
        get_diff(staged, range)
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();

    match cli.command {
        Commands::Commit {
            unstaged,
            range,
            stdin,
            json,
            apply,
        } => {
            let diff = match read_diff_source(stdin, !unstaged, range.as_deref()) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("{} {}", "error:".red().bold(), e);
                    return ExitCode::from(2);
                }
            };

            let files = parse_unified_diff(&diff);
            if files.is_empty() {
                eprintln!(
                    "{}",
                    "No diff found. Stage files with `git add` or pass `--unstaged` / `--range`."
                        .yellow()
                );
                return ExitCode::from(1);
            }

            let analysis = analyze_diff(&files);
            if json {
                if let Ok(text) = serde_json::to_string_pretty(&analysis) {
                    println!("{}", text);
                }
            } else {
                println!("{}", analysis.full_message);
            }

            if apply {
                match run_git_commit(&analysis.full_message) {
                    Ok(out) => {
                        println!("\n{} Commit created:\n{}", "✔".green().bold(), out.trim());
                    }
                    Err(e) => {
                        eprintln!("{} {}", "error:".red().bold(), e);
                        return ExitCode::from(1);
                    }
                }
            }

            ExitCode::SUCCESS
        }

        Commands::Pr {
            range,
            unstaged,
            stdin,
            json,
        } => {
            let diff = match read_diff_source(stdin, !unstaged, range.as_deref()) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("{} {}", "error:".red().bold(), e);
                    return ExitCode::from(2);
                }
            };

            let files = parse_unified_diff(&diff);
            if files.is_empty() {
                eprintln!(
                    "{}",
                    "No diff found. Pass `--range main..HEAD` or stage changes first.".yellow()
                );
                return ExitCode::from(1);
            }

            let analysis = analyze_diff(&files);
            if json {
                if let Ok(text) = serde_json::to_string_pretty(&analysis) {
                    println!("{}", text);
                }
            } else {
                let branch = get_current_branch();
                let md = render_pr_markdown(&analysis, branch.as_deref());
                println!("{}", md);
            }

            ExitCode::SUCCESS
        }

        Commands::Stats { unstaged, range } => {
            let diff = match get_diff(!unstaged, range.as_deref()) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("{} {}", "error:".red().bold(), e);
                    return ExitCode::from(2);
                }
            };

            let files = parse_unified_diff(&diff);
            if files.is_empty() {
                println!("{}", "No changes detected.".yellow());
                return ExitCode::SUCCESS;
            }

            let analysis = analyze_diff(&files);
            println!(
                "{} {} ({} file(s), {} / {})",
                "Suggested:".cyan().bold(),
                analysis.header.bold(),
                analysis.total_files,
                format!("+{}", analysis.total_insertions).green(),
                format!("-{}", analysis.total_deletions).red()
            );
            println!();
            for (cat, items) in &analysis.categories {
                println!("  {}", cat.bold().underline());
                for item in items {
                    println!("    • {}", item);
                }
            }

            ExitCode::SUCCESS
        }

        Commands::Lint {
            message,
            file,
            max_length,
            json,
        } => {
            let raw = if let Some(path) = file {
                match fs::read_to_string(&path) {
                    Ok(content) => content,
                    Err(e) => {
                        eprintln!(
                            "{} Failed to read '{}': {}",
                            "error:".red().bold(),
                            path.display(),
                            e
                        );
                        return ExitCode::from(2);
                    }
                }
            } else if let Some(msg) = message {
                msg
            } else {
                let mut buf = String::new();
                if let Err(e) = io::stdin().read_to_string(&mut buf) {
                    eprintln!("{} Failed to read stdin: {}", "error:".red().bold(), e);
                    return ExitCode::from(2);
                }
                buf
            };

            let result = lint_commit_message(&raw, max_length);
            if json {
                if let Ok(text) = serde_json::to_string_pretty(&result) {
                    println!("{}", text);
                }
            } else if result.valid {
                println!(
                    "{} Valid Conventional Commit: {}",
                    "✔".green().bold(),
                    result.header
                );
                for warn in &result.warnings {
                    println!("  {} {}", "WARN".yellow().bold(), warn);
                }
            } else {
                println!(
                    "{} Invalid commit message: {}",
                    "✖".red().bold(),
                    result.header
                );
                for err in &result.errors {
                    println!("  {} {}", "ERROR".red().bold(), err);
                }
                for warn in &result.warnings {
                    println!("  {} {}", "WARN".yellow().bold(), warn);
                }
            }

            if result.valid {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }

        Commands::Changelog {
            range,
            limit,
            title,
        } => match read_git_log(range.as_deref(), limit) {
            Ok(records) if records.is_empty() => {
                eprintln!("{}", "No commits found in the requested range.".yellow());
                ExitCode::from(1)
            }
            Ok(records) => {
                print!("{}", render_changelog(&records, &title));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("{} {}", "error:".red().bold(), e);
                ExitCode::from(2)
            }
        },
    }
}
