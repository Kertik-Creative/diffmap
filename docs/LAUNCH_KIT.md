# `diffmap` Promotion & Directory Submission Kit

Everything technical inside the repository, GitHub Releases, GitHub Pages, `llms.txt`, multi-agent plugin manifests, and the Official MCP Registry (`registry.modelcontextprotocol.io`) is automated in-repo.

Below are direct 1-click directory submission links and ready-to-paste launch posts for external community platforms that require your personal browser session.

---

## 1. AI Agent & MCP Directories (1-Click Submit)

| Directory | Submission URL | Notes |
| --- | --- | --- |
| **Official MCP Registry** | `https://registry.modelcontextprotocol.io/v0.1/servers?search=diffmap` | Automated via `.github/workflows/publish-mcp.yml` (`io.github.Kertik-Creative/diffmap`) |
| **Glama MCP Directory** | `https://glama.ai/mcp/servers` (Click **Add Server**) | `glama.json` is already in repo root with `Kertik-Creative` listed under `maintainers` for instant ownership claim |
| **Smithery** | `https://smithery.ai/new` | Paste `https://github.com/Kertik-Creative/diffmap` |
| **mcp.so** | `https://mcp.so/submit` | Paste `https://github.com/Kertik-Creative/diffmap` |
| **PulseMCP** | `https://www.pulsemcp.com/submit` | Paste `https://github.com/Kertik-Creative/diffmap` |
| **Skills.sh / `npx skills`** | Automatic | `SKILL.md` + `skills/diffmap/SKILL.md` work immediately with `npx skills add Kertik-Creative/diffmap` |

### `punkpeye/awesome-mcp-servers` Entry Line
If you open a PR to `https://github.com/punkpeye/awesome-mcp-servers` under **Developer Tools**:
```markdown
- [Kertik-Creative/diffmap](https://github.com/Kertik-Creative/diffmap) 🦀 🏠 - Deterministic git diff compression (80–98% token savings), Tree-sitter AST symbol diffs, and repo-wide caller blast-radius analysis with a `<300`-token stdio MCP schema.
```

---

## 2. Show HN Post (`https://news.ycombinator.com/submit`)

**Title:**
`Show HN: Diffmap – Rust CLI and <300-tok MCP to cut git diff tokens by 90%+`

**URL:**
`https://github.com/Kertik-Creative/diffmap`

**First Comment:**
```text
Hi HN! Coding agents burn huge chunks of context re-reading raw `git diff` walls (lockfile churn, context lines, boilerplate), while humans reviewing 2,000-line agent PRs get lost in flat alphabetical file lists.

I built `diffmap` — a single offline Rust binary (zero LLM calls, 100% deterministic) with two outputs from the same static-analysis engine:

1. For coding agents (`diffmap --compact` / `diffmap mcp`): compresses a ~14.8k-token multi-language diff down to ~360 tokens (98% saved) using Tree-sitter AST symbol diffing (Rust, TS/JS, Python, Go), parallel `rayon` caller/blast-radius scanning, and deterministic risk flags (`PUBLIC_API_CHANGE`, `SECURITY_SENSITIVE`, `DELETED_TEST`, `UNTESTED_CHANGE`). Each hunk gets a short ID (`H1`, `H2`, ...) so an agent only expands raw diffs it actually needs (`diffmap hunk H1`). The built-in stdio MCP server keeps its entire 3-tool JSON schema under 300 tokens so it doesn't waste the context it's saving.

2. For humans (`diffmap --open` / `--html`): emits a single zero-CDN dark-mode HTML file with an interactive SVG blast-radius dependency graph, layer filters, expandable colored diffs, and a "Copy Compact Map (for AI)" button.

Live interactive HTML demo: https://htmlpreview.github.io/?https://github.com/Kertik-Creative/diffmap/blob/main/site/demo.html
1-line install: `curl -fsSL https://raw.githubusercontent.com/Kertik-Creative/diffmap/main/install.sh | sh`

Would love feedback on additional risk heuristics or language grammars to add next!
```

---

## 3. Reddit (`r/ClaudeAI`, `r/rust`, `r/LocalLLaMA`)

**Title:**
`I built diffmap in Rust — cuts git diff context tokens by 80–98% with Tree-sitter AST symbol maps, caller blast radius, and a <300-token MCP server (MIT)`

**Body:**
```markdown
Every time Claude Code / Cursor / Codex runs `git diff` on a branch with lockfile edits or multi-file refactors, it dumps thousands of raw tokens into context — and bloated MCP tool schemas often eat thousands more before you even start.

**`diffmap`** (`https://github.com/Kertik-Creative/diffmap`) is a single deterministic Rust binary (no LLM calls, offline) that:
- Parses `git diff`, extracts changed functions/types/signatures via **Tree-sitter** (Rust, TS/TSX, JS, Python, Go + generic fallback)
- Scans tracked repo files in parallel (`rayon`) to find **downstream callers/importers** (blast radius)
- Collapses lockfiles/snapshots/minified noise automatically and flags `PUBLIC_API_CHANGE`, `SECURITY_SENSITIVE`, `DELETED_TEST`, and `UNTESTED_CHANGE` (never dropped even under tight `--budget` caps)
- Exposes a 3-tool stdio MCP server (`diff_map`, `diff_hunk`, `diff_callers`) whose **entire tool schema is <300 tokens**
- Also generates a **zero-CDN single-file interactive HTML review map** (`diffmap --open`) with a clickable SVG blast-radius graph: https://htmlpreview.github.io/?https://github.com/Kertik-Creative/diffmap/blob/main/site/demo.html

Install in one command:
- Claude Code plugin: `/plugin marketplace add Kertik-Creative/diffmap` -> `/plugin install diffmap@diffmap`
- Portable skill: `npx skills add Kertik-Creative/diffmap`
- Binary: `curl -fsSL https://raw.githubusercontent.com/Kertik-Creative/diffmap/main/install.sh | sh`
```

---

## 4. X / Bluesky Post

```text
Built diffmap in Rust 🦀

Cuts `git diff` tokens by 80–98% (~14.8k -> ~360 tok) for coding agents while flagging public API changes, deleted tests & caller blast radius via Tree-sitter.

Includes:
- <300-token stdio MCP server
- Zero-CDN interactive SVG HTML review map

Live demo + 1-line install:
https://github.com/Kertik-Creative/diffmap
```
