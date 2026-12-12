# Gpui-Shell skills branch

Agent skills (`SKILL.md`) that keep GitHub work organized, reviewable and secure for the
[Gpui-Shell](https://github.com/Bizasbot/Gpui-Shell) project. The code lives on `main`; this branch only distributes the skills.

| Skill | Purpose |
| --- | --- |
| `github-repo-security` | Safe publishing: scans, protected `main`, release checksums |
| `branch-pr` | Pull requests that follow the repository policy |
| `chained-pr` | Split big changes into reviewable chained PRs |
| `work-unit-commits` | Commits as reviewable work units, tests and docs with the code |
| `issue-creation` | Evidence-based GitHub issues |
| `comment-writer` | Direct, warm review and issue comments |
| `cognitive-doc-design` | Docs that reduce cognitive load |

## Install

```bash
git clone --branch skills --single-branch https://github.com/Bizasbot/Gpui-Shell.git gpui-shell-skills
cp -r gpui-shell-skills/skills/* ~/.agents/skills/   # or your agent's skills folder
```

Review a skill before using it: skills are instructions your agent will follow.
Most skills here were authored by gentleman-programming (see each `metadata.author`); `github-repo-security` is original. MIT licensed.

## Contributing

Open a pull request against `skills`; `CODEOWNERS` requires owner review. Never include credentials, local paths or personal data.
