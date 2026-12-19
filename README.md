# `diffmap`

**Deterministic blast-radius review maps and token-budgeted diff compression for humans and coding agents.**

A single, offline, zero-LLM Rust binary that parses any `git diff`, extracts changed symbols with **Tree-sitter**, scans the repo in parallel for callers/importers (**blast radius**), flags risks, collapses lockfile/generated noise, and emits:

1. **Token-budgeted compact map (`--compact` / `diffmap mcp`)** — cuts diff tokens by ~80–90% with short hunk IDs (`H1`, `H2`, …) for on-demand drill-down.
2. **Single-file interactive HTML review map (`--html` / `--open`)** — clickable SVG blast-radius dependency graph, layer grouping, risk pills, and expandable colored diffs. **Zero CDN links.**

---

## Install

```bash
cargo install --path .
```

## Quickstart

```bash
# Compact token-saving map (working tree, or main...HEAD if clean)
diffmap

# Specific revision range or PR
diffmap main...HEAD --budget 800
diffmap --staged
diffmap --pr 42

# Drill down into one exact hunk or find callers
diffmap hunk H1 main...HEAD
diffmap callers verify_jwt main...HEAD

# Generate & open a single-file interactive HTML review map
diffmap main...HEAD --open
diffmap main...HEAD --html review.html

# Machine-readable JSON
diffmap main...HEAD --json

# Pipe any diff from stdin
git diff HEAD~3 | diffmap -
```

## Example Output

```text
DIFFMAP HEAD~1..HEAD | 7 files (+429 -415) | ~5,400 -> ~230 tok (96% saved)
RISKS: [4 HIGH, 1 MED] DELETED_TEST (tests/auth_test.rs), PUBLIC_API_CHANGE (src/auth/token.rs), SECURITY_SENSITIVE (src/auth/token.rs), UNTESTED_CHANGE (src/api/billing.rs)

[CORE] src/auth/token.rs (+1 -1)  blast: 1 callers  !PUBLIC_API_CHANGE  !SECURITY_SENSITIVE
  H1 fn verify_jwt [sig changed]
  callers: src/api/middleware.rs
[TESTS] tests/auth_test.rs (+0 -4)  !DELETED_TEST
  H2 fn test_jwt_expired [deleted]
[API] src/api/billing.rs (+20 -0)  !UNTESTED_CHANGE
  H3 fn create_invoice [modified]
[NOISE] 1 collapsed: Cargo.lock (+400 -400)
Tip: `diffmap hunk H1` for raw diff | `diffmap callers <symbol>` for full callers
```

## MCP Server (Ultra-Lean Schema < 300 Tokens)

`diffmap mcp` exposes 3 stdio tools (`diff_map`, `diff_hunk`, `diff_callers`) with zero external dependencies and a tiny JSON schema so it doesn't eat the context window you're trying to save.

### Claude Code / Cursor / Codex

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

## How It Works

1. **Git Diff Parser (`src/git.rs`)** — parses unified diffs including new, deleted, renamed, and binary files.
2. **Tree-sitter AST Extractor (`src/lang.rs`)** — extracts functions, methods, classes, structs, traits, interfaces, enums, and visibility for **Rust, TypeScript/TSX, JavaScript, Python, and Go** (with a clean generic fallback for other files).
3. **Parallel Blast-Radius Scanner (`src/graph.rs`)** — scans tracked repository files in parallel (`rayon`) with whole-word boundary matching to find callers and importers.
4. **Risk & Noise Engine (`src/risk.rs`)** — classifies layers (`API`, `CORE`, `DATA`, `UI`, `TESTS`, `CONFIG`, `DOCS`), collapses lockfiles/minified/snapshot noise, and flags:
   - `PUBLIC_API_CHANGE`
   - `SECURITY_SENSITIVE`
   - `DELETED_TEST`
   - `UNTESTED_CHANGE`
   - `HIGH_FAN_IN`
   - `MASSIVE_CHURN`
5. **Budget Packer (`src/budget.rs`, `src/render_compact.rs`)** — ranks changes by risk × blast radius and packs within `--budget <tokens>` without ever dropping `HIGH` risk alerts.
6. **Self-Contained HTML Report (`src/render_html.rs`)** — embeds XSS-safe JSON into a single zero-CDN dark-mode HTML file with an interactive SVG blast-radius graph and one-click "Copy Compact Map (for AI)".

## License

MIT
