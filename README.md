# git-sage

A lightweight, offline-first Rust CLI that analyzes local `git diff` output to generate **Conventional Commits** messages, **Pull Request** Markdown summaries, and categorized change statistics.

## Features

- **Conventional Commits inference:** Automatically detects commit type (`feat`, `fix`, `docs`, `test`, `ci`, `build`, `refactor`, `chore`), scope, and potential `BREAKING CHANGE`s
- **Symbol extraction:** Identifies added/updated functions and structs right from diff hunks
- **PR summary generator:** Produces structured Markdown PR descriptions with diff stats, categorized changes, and a test checklist
- **Direct commit support:** Optionally apply the generated commit message with `--apply`
- **Machine-readable output:** `--json` flag for integrating into scripts or editor plugins

## Usage

```bash
cargo build --release

# Analyze staged changes and print a Conventional Commit message
git-sage commit

# Analyze unstaged changes
git-sage commit --unstaged

# Analyze staged changes and commit immediately
git-sage commit --apply

# Generate a Markdown PR description for a branch range
git-sage pr --range main..HEAD

# View categorized change stats
git-sage stats --unstaged

# Pipe any unified diff via stdin
git diff HEAD~1 | git-sage commit --stdin
```

## Example Output

```text
feat(auth): add src/auth/jwt.rs

- Add `src/auth/jwt.rs` (sign_token, verify_token; +42/-0)
```
