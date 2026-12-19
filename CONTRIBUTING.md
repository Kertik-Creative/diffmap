# Contributing to `diffmap`

Thanks for helping improve `diffmap`!

## Local Setup

Requires Rust stable (`rustup` recommended) and `git`.

```bash
git clone https://github.com/KertikAntigravity/diffmap.git
cd diffmap
cargo test
```

## Module Map

| File | Responsibility |
| --- | --- |
| `src/model.rs` | Core serializable data models (`DiffAnalysis`, `DiffFile`, `DiffHunk`, `RiskFlag`, etc.) |
| `src/git.rs` | Git diff loading (working tree, staged, ranges, PR, stdin) and unified diff parsing |
| `src/lang.rs` | Tree-sitter AST symbol & signature-change extractors (Rust, TS/TSX, JS, Python, Go) + fallback |
| `src/graph.rs` | Parallel (`rayon`) repo-wide blast-radius caller/importer scanner |
| `src/risk.rs` | Layer classifier, noise-file collapser, and deterministic risk rule engine |
| `src/budget.rs` | Code-calibrated token estimator, priority scoring, and hunk ID assignment |
| `src/render_compact.rs` | Token-budgeted compact text, JSON, `hunk`, and `callers` renderers |
| `src/render_html.rs` | XSS-safe JSON embedding into `src/templates/report.html` (zero-CDN single-file HTML) |
| `src/mcp.rs` | Zero-dependency JSON-RPC 2.0 stdio MCP server (`< 300`-token schema) |

## Adding a Tree-sitter Language Grammar

1. Add the grammar crate to `Cargo.toml` (targeting `tree-sitter-language ^0.1` to match `tree-sitter 0.25`).
2. Map its file extension in `detect_language` in `src/lang.rs`.
3. Add a `collect_<lang>` AST walker in `src/lang.rs` and wire it into `extract_symbols`.
4. Add unit tests covering public/private symbols and signature changes.

## Adding a Risk Rule

1. Add a variant to `RiskKind` in `src/model.rs`.
2. Implement the deterministic check in `evaluate_risks` in `src/risk.rs`.
3. Add unit tests covering both positive and negative cases in `src/risk.rs`.

## Before Opening a PR

Please ensure all checks pass (matching CI):

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```
