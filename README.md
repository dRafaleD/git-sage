# git-sage

[![CI](https://github.com/dRafaleD/git-sage/actions/workflows/ci.yml/badge.svg)](https://github.com/dRafaleD/git-sage/actions/workflows/ci.yml)
[![Rust](https://img.shields.io/badge/rust-2021-orange.svg)](https://www.rust-lang.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

A lightweight, offline-first Rust CLI that analyzes local `git diff` output to generate **Conventional Commits** messages, **Pull Request** Markdown summaries, and categorized change statistics.

![git-sage demo](assets/demo.svg)

## Features

- **Conventional Commits inference:** Automatically detects commit type (`feat`, `fix`, `docs`, `test`, `ci`, `build`, `refactor`, `chore`), scope, and potential `BREAKING CHANGE`s
- **Symbol extraction:** Identifies added/updated functions and structs directly from diff hunks
- **PR summary generator:** Produces structured Markdown Pull Request descriptions with diff stats, categorized changes, and a test checklist
- **Direct commit support:** Optionally apply the generated commit message with `--apply`
- **Pipe & automation friendly:** Supports `--stdin` for piped diffs and `--json` for machine-readable output

## Installation

```bash
cargo install --git https://github.com/dRafaleD/git-sage
```

Or build locally:

```bash
git clone https://github.com/dRafaleD/git-sage.git
cd git-sage
cargo build --release
```

## Usage

```bash
# Analyze staged changes and print a Conventional Commit message
git-sage commit

# Analyze unstaged working tree changes
git-sage commit --unstaged

# Analyze staged changes and commit immediately
git-sage commit --apply

# Generate a Markdown PR description for a branch range
git-sage pr --range main..HEAD

# View categorized change stats
git-sage stats --unstaged

# Pipe any unified diff via stdin
git diff HEAD~1 | git-sage commit --stdin

# Lint a commit message (or use as a git commit-msg hook)
git-sage lint "feat(auth): add refresh tokens"
git-sage lint --file .git/COMMIT_EDITMSG

# Generate a categorized Markdown CHANGELOG from git history
git-sage changelog --limit 30 --title "v0.2.0"
```

## License

This project is licensed under the [MIT License](LICENSE).
