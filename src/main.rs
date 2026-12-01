mod analyzer;
mod git;

use analyzer::{analyze_diff, render_pr_markdown};
use clap::{Parser, Subcommand};
use colored::*;
use git::{get_current_branch, get_diff, parse_unified_diff, run_git_commit};
use std::io::{self, Read};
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
    }
}
