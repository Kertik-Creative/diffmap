# `diffmap`

[![CI](https://github.com/Kertik-Creative/diffmap/actions/workflows/ci.yml/badge.svg)](https://github.com/Kertik-Creative/diffmap/actions/workflows/ci.yml)
[![MCP Registry](https://img.shields.io/badge/MCP_Registry-io.github.Kertik--Creative%2Fdiffmap-58a6ff)](https://registry.modelcontextprotocol.io/v0.1/servers?search=diffmap)
[![Live Demo](https://img.shields.io/badge/Live_Demo-Interactive_HTML_Map-3fb950)](https://htmlpreview.github.io/?https://github.com/Kertik-Creative/diffmap/blob/main/site/demo.html)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-stable-orange.svg)](https://www.rust-lang.org/)

<!-- mcp-name: io.github.Kertik-Creative/diffmap -->

**Deterministic blast-radius review maps and token-budgeted diff compression for AI coding agents and humans.**

A single, offline, zero-LLM Rust binary that parses any `git diff`, extracts changed symbols with **Tree-sitter**, scans the repo in parallel for callers/importers (**blast radius**), flags risks, collapses lockfile/generated noise, and produces two first-class outputs:

1. **Token-budgeted compact map (`--compact` / `diffmap mcp`)** — cuts diff context tokens by **~80–98%** with short hunk IDs (`H1`, `H2`, …) for on-demand drill-down.
2. **Single-file interactive HTML review map (`--html` / `--open`)** — clickable SVG blast-radius dependency graph, layer grouping, risk pills, expandable colored diffs, and a one-click **Copy Compact Map (for AI)** button. **Zero external CDN links.**

**[Open Live Interactive HTML Demo &rarr;](https://htmlpreview.github.io/?https://github.com/Kertik-Creative/diffmap/blob/main/site/demo.html)** &middot; **[`llms.txt`](https://raw.githubusercontent.com/Kertik-Creative/diffmap/main/llms.txt)** &middot; **[`llms-full.txt`](https://raw.githubusercontent.com/Kertik-Creative/diffmap/main/llms-full.txt)** &middot; **[`SKILL.md`](https://raw.githubusercontent.com/Kertik-Creative/diffmap/main/skills/diffmap/SKILL.md)**

---

## Install (Humans & AI Agents)

### 1-Line Prebuilt Binary (macOS & Linux — no Rust required)

```bash
curl -fsSL https://raw.githubusercontent.com/Kertik-Creative/diffmap/main/install.sh | sh
```

### AI Coding Agent Harnesses (1-Command Setup)

| Agent / Ecosystem | Install Command |
| --- | --- |
| **Portable Skill (`npx skills`)** | `npx skills add Kertik-Creative/diffmap` |
| **Claude Code Plugin** | `/plugin marketplace add Kertik-Creative/diffmap` then `/plugin install diffmap@diffmap` |
| **Gemini CLI Extension** | `gemini extensions install https://github.com/Kertik-Creative/diffmap` |
| **Codex / Cursor / Antigravity** | Add `diffmap mcp` to `mcpServers` (see below) or load workspace plugin |
| **Cargo (from source)** | `cargo install --git https://github.com/Kertik-Creative/diffmap` |

---

## Quickstart

```bash
# Compact token-saving map (working tree, or auto-diffs main...HEAD if clean)
diffmap

# Specific revision range, staged changes, or GitHub PR
diffmap main...HEAD --budget 800
diffmap --staged
diffmap --pr 42

# Drill down into one exact hunk or find callers
diffmap hunk H1 main...HEAD
diffmap callers verify_jwt main...HEAD

# Generate & open a single-file interactive HTML review map
diffmap main...HEAD --open
diffmap main...HEAD --html review.html

# Machine-readable JSON or piped stdin
diffmap main...HEAD --json
git diff HEAD~3 | diffmap -
```

## Measured Benchmark Output

On a realistic 6-file multi-language diff (Rust, TypeScript, Python, tests, and a 400-package `Cargo.lock` bump):

```text
DIFFMAP HEAD~1..HEAD | 6 files (+425 -407) | ~14785 -> ~360 tok (98% saved)
RISKS: [4 HIGH, 2 MED] PUBLIC_API_CHANGE (src/auth/token.rs), SECURITY_SENSITIVE (src/auth/token.rs), DELETED_TEST (tests/auth_test.rs), SECURITY_SENSITIVE (tests/auth_test.rs), PUBLIC_API_CHANGE (scripts/sync.py), UNTESTED_CHANGE (src/api/billing.rs)

[CORE] src/auth/token.rs (+2 -2)  blast: 1 callers  !PUBLIC_API_CHANGE  !SECURITY_SENSITIVE
  H1 fn verify_jwt [sig changed]
  callers: src/api/middleware.rs
[TESTS] tests/auth_test.rs (+0 -2)  !DELETED_TEST  !SECURITY_SENSITIVE
  H2 fn test_jwt_expired [deleted]
[API] src/api/billing.rs (+20 -0)  !UNTESTED_CHANGE
  H3 fn create_invoice [modified]
[OTHER] scripts/sync.py (+2 -2)  !PUBLIC_API_CHANGE
  H4 fn sync_all [sig changed]
[UI] web/client.ts (+1 -1)
  H5 fn fetchInvoice [modified]
[NOISE] 1 collapsed: Cargo.lock (+400 -400)
Tip: `diffmap hunk H1` for raw diff | `diffmap callers <symbol>` for full callers
```

**~14,785 tokens &rarr; ~360 tokens (98% saved)** — while preserving every high-severity risk flag and caller relationship.

## CLI Reference

| Command / Flag | Description |
| --- | --- |
| `diffmap [RANGE]` | Analyze working tree (or `main...HEAD` / `master...HEAD` if clean), `<range>`, or `-` (stdin) |
| `--staged` | Analyze staged (`--cached`) changes |
| `--pr <NUM>` | Analyze a GitHub pull request via `gh pr diff` |
| `--compact` | Emit compact token-budgeted map (default output) |
| `--budget <N>` | Target token budget for compact output (default: `1200`) |
| `--html <PATH>` | Write a self-contained interactive HTML review map to `PATH` |
| `--open` | Write HTML review map to a temp file and open in your browser |
| `--json` | Emit structured JSON analysis |
| `--repo <PATH>` | Target repository path (defaults to current directory) |
| `--no-graph` | Skip repo-wide blast-radius caller scan |
| `diffmap hunk <ID> [RANGE]` | Print raw unified diff for a specific hunk ID (e.g. `H1`) |
| `diffmap callers <QUERY> [RANGE]` | List repo callers/importers matching a symbol or file path |
| `diffmap mcp [--repo <PATH>]` | Run zero-dependency stdio MCP server |

## MCP Server (Ultra-Lean `< 300`-Token Schema)

`diffmap mcp` (registered as **`io.github.Kertik-Creative/diffmap`** in the Official MCP Registry) exposes 3 stdio tools (`diff_map`, `diff_hunk`, `diff_callers`) with zero external dependencies and a `< 300`-token JSON schema so it never bloats the context window you're trying to save.

```json
{
  "mcpServers": {
    "diffmap": {
      "command": "diffmap",
      "args": ["mcp"]
    }
  }
}
```

### Drop-In `CLAUDE.md` / `AGENTS.md` Rule

```markdown
- Prefer `diffmap --compact --budget 800` (or the `diff_map` MCP tool) instead of running raw `git diff`.
- Check `RISKS:` flags first, expand individual hunks with `diffmap hunk <ID>`, and inspect downstream callers with `diffmap callers <symbol>`.
```

## Supported Languages & Risk Rules

- **Tree-sitter AST extraction:** Rust, TypeScript, TSX, JavaScript, Python, Go (plus a generic fallback scanner for other languages).
- **Layers:** `API`, `CORE`, `DATA`, `UI`, `TESTS`, `CONFIG`, `DOCS`, `OTHER`.
- **Automatic noise collapsing:** lockfiles (`Cargo.lock`, `package-lock.json`, `pnpm-lock.yaml`, `yarn.lock`, `poetry.lock`, `uv.lock`, `go.sum`, `Gemfile.lock`), `*.min.js`, `*.min.css`, `*.snap`, `*.pb.go`, `*.generated.*`, `dist/`, `build/`.
- **Deterministic risk flags (never dropped under tight budgets):**
  - `PUBLIC_API_CHANGE` — public symbol signature changed or deleted
  - `SECURITY_SENSITIVE` — touches auth/jwt/crypto/token/secret/permission/workflow paths or symbols
  - `DELETED_TEST` — removes a test function or test case
  - `UNTESTED_CHANGE` — substantial core/API/data change with no matching test edit in the diff
  - `HIGH_FAN_IN` — 3+ repo callers reference the changed file or symbols
  - `MASSIVE_CHURN` — 300+ changed lines in one non-noise file

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the module map, local setup, and pre-PR checks.

## License

[MIT](LICENSE)
