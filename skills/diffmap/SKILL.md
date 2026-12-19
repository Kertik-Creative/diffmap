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

### 1. Start with the Compact Map (Saves ~80–98% of Tokens)

**Via MCP (`diffmap mcp`):**
Call `diff_map` with `{ "budget": 800 }` (or optional `"range": "main...HEAD"`).

**Via CLI:**
```bash
diffmap --compact --budget 800
# Or for a specific branch/range/PR/staged diff:
diffmap main...HEAD --budget 800
diffmap --staged --budget 800
diffmap --pr 42 --budget 800
```

### 2. Triage Deterministic Risk Flags First
Always address `HIGH` and `MED` flags in the `RISKS:` header before approving or committing changes:
- `PUBLIC_API_CHANGE` — exported/public symbol signature changed or was deleted; verify downstream callers.
- `SECURITY_SENSITIVE` — touches auth, JWT, crypto, tokens, secrets, permissions, migrations, or CI workflows.
- `DELETED_TEST` — removes a test function or test case.
- `UNTESTED_CHANGE` — modifies 15+ lines (or 2+ callers) in `CORE` / `API` / `DATA` with no matching test edit in the diff.
- `HIGH_FAN_IN` — 3+ files across the repo reference the modified file or symbol.

### 3. Drill Down Only Into Hunks You Need
Never read full 2,000-line diffs when one hunk answers the question:
- **MCP:** `diff_hunk({ "id": "H1", "range": "main...HEAD" })`
- **CLI:** `diffmap hunk H1 main...HEAD`

### 4. Inspect Repo-Wide Caller Blast Radius
Before changing a public signature or reviewing a refactor, inspect every caller in the repository:
- **MCP:** `diff_callers({ "query": "verify_jwt", "range": "main...HEAD" })`
- **CLI:** `diffmap callers verify_jwt main...HEAD`

### 5. Generate a Shareable Human Review Map (When Requested)
When the user asks for a visual code review report or PR summary artifact:
```bash
diffmap main...HEAD --html diffmap-review.html
# or open directly in browser:
diffmap main...HEAD --open
```
Produces a single self-contained, zero-CDN HTML file with an interactive SVG blast-radius graph and expandable colored diffs.
