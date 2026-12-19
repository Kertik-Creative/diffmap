# AGENTS.md

## Working on the `diffmap` Repository

- **Language & edition:** Rust 2021 (`Cargo.toml`).
- **Design invariants:**
  1. Zero LLM API calls — all analysis must remain 100% local, offline, and deterministic.
  2. Total MCP `tools/list` schema in `src/mcp.rs` must stay `< 300` estimated tokens (enforced by `mcp::tests::mcp_tools_schema_is_under_300_tokens`).
  3. High-severity risk alerts (`PUBLIC_API_CHANGE`, `SECURITY_SENSITIVE`, `DELETED_TEST`) must never be silently dropped under tight `--budget` limits.
  4. HTML output (`src/templates/report.html` + `src/render_html.rs`) must contain zero external CDN requests and escape `</` (`<\/`), `\u2028`, and `\u2029` when embedding JSON.
- **Pre-commit verification:**
  ```bash
  cargo fmt --check
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```

---

## Drop-In Rule Snippet for Your Own Repositories (`CLAUDE.md` / `AGENTS.md`)

Copy the block below into any project's `CLAUDE.md` or `AGENTS.md` to automatically cut diff context tokens by 80–98%:

```markdown
## Git Diff & Code Review Token Discipline (`diffmap`)

- Prefer `diffmap --compact --budget 800` (or the `diff_map` MCP tool) instead of running raw `git diff`.
- Inspect `RISKS:` flags (`PUBLIC_API_CHANGE`, `SECURITY_SENSITIVE`, `DELETED_TEST`, `UNTESTED_CHANGE`) first.
- Expand only specific hunks you need via `diffmap hunk <ID>` (`diff_hunk`) and verify downstream impact via `diffmap callers <symbol>` (`diff_callers`).
```
