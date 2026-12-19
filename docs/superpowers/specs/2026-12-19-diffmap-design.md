# `diffmap` — Design Document

## 1. Intent & Why
Coding agents routinely generate 500–10,000-line diffs and burn massive context windows re-reading raw `git diff` noise. Existing tools split this problem in half: visual diff tools don't save agent tokens, and CLI token compressors don't give humans an architectural picture.

`diffmap` is a single, sub-second, deterministic Rust binary (no LLM calls, 100% offline) that parses any `git diff`, extracts changed symbols and repo-wide blast radius, and outputs:
1. A token-budgeted compact map (`--compact` + ultra-lean stdio MCP server) that cuts diff tokens by ~80–90% while letting agents fetch exact hunks on demand.
2. A single-file interactive HTML review map (`--html` / `--open`) with a clickable SVG blast-radius graph, layer grouping, risk badges, and expandable diffs — zero CDN dependencies, shareable as one file.

## 2. Goals, Non-Goals, Anti-Goals
- **Goals:**
  - Zero-config on any Git repo: `diffmap` (working tree, or `main...HEAD` / `master...HEAD` if clean), `diffmap <rev-range>`, `--staged`, `--pr <num>` (via `gh`), or stdin (`git diff | diffmap -`).
  - True AST symbol & import extraction via Tree-sitter for Rust, TypeScript/JavaScript, Python, and Go, plus a clean generic fallback for everything else.
  - Deterministic repo-wide blast-radius scan (finds callers/importers of modified files & exported symbols across tracked repo files).
  - Deterministic risk flags: `PUBLIC_API_CHANGE`, `UNTESTED_CHANGE`, `DELETED_TEST`, `HIGH_FAN_IN`, `SECURITY_SENSITIVE`, `MASSIVE_CHURN`, and automatic noise collapsing for lockfiles/generated/minified files.
  - Strict `--budget <tokens>` packer that ranks changes by risk × blast radius, always preserves risk warnings and the structural overview, and tags each hunk with a short ID (`H1`, `H2`, …) for on-demand drill-down (`diffmap hunk H3`).
  - Minimal-schema stdio MCP server (`diffmap mcp`) with 3 tools (`diff_map`, `diff_hunk`, `diff_callers`) totaling <300 schema tokens.
  - Ship-ready open-source repo: MIT license, README with real before/after token-savings benchmarks, MCP config snippets, and automated test suite.
- **Non-Goals (v1):** No LLM API calls, no cloud hosting/accounts, no full LSP/compiler type-checking, no GitHub App backend.
- **Anti-Goals:** Never silently drop high-risk flags (`SECURITY_SENSITIVE`, `DELETED_TEST`, `PUBLIC_API_CHANGE`) to meet a token budget; never ship a bloated MCP schema; never rely on external CDN scripts in the HTML output.

## 3. Approaches Considered
1. **Human-First Visual Map only** — great README visuals, doesn't save agent tokens.
2. **Agent Token-Saver CLI/MCP only** — high token savings, lacks shareable visual artifact.
3. **Dual-Mode Deterministic Engine (Selected)** — one Rust analysis core feeding both a token-budgeted compact/MCP renderer and a single-file interactive HTML renderer.
