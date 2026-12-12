---
name: github-repo-security
description: >
  Publish and maintain a GitHub repository safely. Trigger: creating a public repo, first push,
  release, branch protection, leak concerns, repository hardening.
license: MIT
metadata:
  version: "1.0"
---

## When to use

Before the first push of a project to GitHub, before every release, and when setting up repository settings.

## Checklist (in order)

1. **Scan before pushing**: `gitleaks git --redact .` (history) and `gitleaks dir --redact .` (working tree). Zero findings, or every finding triaged. A leaked credential must be revoked, never just deleted.
2. **Keep credentials out of git**: add local environment files, private keys and tokens to `.gitignore` before the first commit. Authenticate with `gh auth login` (system keyring) instead of tokens in files or URLs.
3. **Ignore build output**: `target/`, `dist/`, `node_modules/`. Ship binaries as **GitHub Release assets**, never as git objects.
4. **License and ownership**: `LICENSE`, `CODEOWNERS` (owners need write access), `SECURITY.md` with a private reporting route.
5. **Releases**: attach the installer plus `SHA256SUMS.txt`; document how to verify the hash. Tag from `main`.
6. **Protect `main`**: require pull requests and status checks, block force pushes and deletions, turn on the repository's built-in scanning for leaked credentials with push protection, and Dependabot alerts and updates.
7. **Least privilege**: workflows default to `permissions: contents: read`; pin third-party actions to a commit SHA.
8. **Identity**: check `git config user.name` and `user.email` before committing publicly; use the GitHub noreply address if the real one must stay private.

## Commands

```bash
gh repo create <owner>/<name> --public --description "..."
git push -u origin main
gh release create vX.Y.Z <installer> SHA256SUMS.txt --target main
```

## Never

- Force-push `main`, or rewrite published history without telling collaborators.
- Paste tokens into issues, PRs, commit messages or logs.
