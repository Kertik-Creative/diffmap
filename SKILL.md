---
name: diffmap
description: Use before running raw `git diff`, reviewing branches or pull requests, or auditing code changes to cut diff context tokens by 80-98%, surface AST symbol changes, check repo-wide caller blast radius, and flag high-severity risks.
---

# diffmap — Token-Budgeted Git Diff & Blast-Radius Skill

Use `diffmap` instead of dumping raw `git diff` outputs into your context window. It parses any Git diff deterministically (zero LLM calls), extracts changed AST symbols via Tree-sitter (Rust, TypeScript/TSX, JavaScript, Python, Go + generic fallback), scans repo callers in parallel, collapses lockfile/generated noise, and assigns short hunk IDs (`H1`, `H2`, …) for targeted drill-down.

## Installation (if `diffmap` is not on PATH)

```bash
curl -fsSL https://raw.githubusercontent.com/Kertik-Creative/diffmap/main/install.sh | sh
# or: cargo install --git https://github.com/Kertik-Creative/diffmap
```

## Core Agent Workflow

1. **Get the compact structural map first** (`diff_map` MCP tool or `diffmap --compact --budget 800`).
2. **Check `RISKS:` alerts** (`PUBLIC_API_CHANGE`, `SECURITY_SENSITIVE`, `DELETED_TEST`, `UNTESTED_CHANGE`, `HIGH_FAN_IN`).
3. **Fetch individual raw hunks on demand** (`diff_hunk` MCP tool or `diffmap hunk H1`).
4. **Verify downstream callers/importers** (`diff_callers` MCP tool or `diffmap callers <symbol>`).
5. **Export an offline visual review map for humans** (`diffmap --html review.html` or `diffmap --open`).

Full skill instructions also live at `skills/diffmap/SKILL.md`, and complete LLM reference documentation is at `llms.txt` and `llms-full.txt`.
