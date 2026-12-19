use crate::budget::{estimate_tokens, file_priority};
use crate::model::{DiffAnalysis, DiffFile, FileStatus, RiskSeverity};
use std::fmt::Write;

fn format_file_block(file: &DiffFile) -> String {
    let mut out = String::new();
    let status_tag = match &file.status {
        FileStatus::Added => " [NEW]",
        FileStatus::Deleted => " [DEL]",
        FileStatus::Renamed { from } => {
            let _ = write!(
                out,
                "[{}] {from} -> {} [REN] (+{} -{})",
                file.layer, file.path, file.additions, file.deletions
            );
            ""
        }
        FileStatus::Binary => " [BIN]",
        FileStatus::Modified => "",
    };

    if !matches!(&file.status, FileStatus::Renamed { .. }) {
        let _ = write!(
            out,
            "[{}] {}{} (+{} -{})",
            file.layer, file.path, status_tag, file.additions, file.deletions
        );
    }

    if !file.callers.is_empty() {
        let _ = write!(out, "  blast: {} callers", file.callers.len());
    }
    for r in &file.risks {
        if r.severity == RiskSeverity::High || r.severity == RiskSeverity::Medium {
            let _ = write!(out, "  !{}", r.kind);
        }
    }
    out.push('\n');

    // Hunk & symbol summary lines
    for hunk in &file.hunks {
        if hunk.symbols.is_empty() {
            let _ = writeln!(out, "  {} {}", hunk.id, hunk.header);
        } else {
            let sym_desc: Vec<String> = hunk
                .symbols
                .iter()
                .take(3)
                .map(|s| format!("{} {} [{}]", s.kind, s.name, s.change))
                .collect();
            let extra = if hunk.symbols.len() > 3 {
                format!(" (+{} more)", hunk.symbols.len() - 3)
            } else {
                String::new()
            };
            let _ = writeln!(out, "  {} {}{}", hunk.id, sym_desc.join(", "), extra);
        }
    }

    if !file.callers.is_empty() {
        let shown: Vec<&str> = file
            .callers
            .iter()
            .take(3)
            .map(|c| c.caller_file.as_str())
            .collect();
        let more = if file.callers.len() > 3 {
            format!(" (+{} more)", file.callers.len() - 3)
        } else {
            String::new()
        };
        let _ = writeln!(out, "  callers: {}{}", shown.join(", "), more);
    }

    out
}

pub fn render_compact(analysis: &DiffAnalysis, budget: usize) -> String {
    if analysis.files.is_empty() {
        return "No changes found.".to_string();
    }

    // 1. Always keep top-level RISKS summary (never dropped even under tight budget).
    let mut risks_section = String::new();
    let high_count = analysis
        .risks
        .iter()
        .filter(|r| r.severity == RiskSeverity::High)
        .count();
    let med_count = analysis
        .risks
        .iter()
        .filter(|r| r.severity == RiskSeverity::Medium)
        .count();
    if !analysis.risks.is_empty() {
        let items: Vec<String> = analysis
            .risks
            .iter()
            .filter(|r| r.severity != RiskSeverity::Low)
            .take(12)
            .map(|r| format!("{} ({})", r.kind, r.file))
            .collect();
        if !items.is_empty() {
            let _ = writeln!(
                risks_section,
                "RISKS: [{} HIGH, {} MED] {}",
                high_count,
                med_count,
                items.join(", ")
            );
        }
    }

    // 2. Separate noise files vs real files, sorted by priority.
    let mut active_files: Vec<&DiffFile> = analysis.files.iter().filter(|f| !f.is_noise).collect();
    let noise_files: Vec<&DiffFile> = analysis.files.iter().filter(|f| f.is_noise).collect();
    active_files.sort_by(|a, b| {
        file_priority(b)
            .cmp(&file_priority(a))
            .then_with(|| a.path.cmp(&b.path))
    });

    let mut noise_line = String::new();
    if !noise_files.is_empty() {
        let preview: Vec<String> = noise_files
            .iter()
            .take(4)
            .map(|f| format!("{} (+{} -{})", f.path, f.additions, f.deletions))
            .collect();
        let more = if noise_files.len() > 4 {
            format!(" (+{} more)", noise_files.len() - 4)
        } else {
            String::new()
        };
        let _ = writeln!(
            noise_line,
            "[NOISE] {} collapsed: {}{}",
            noise_files.len(),
            preview.join(", "),
            more
        );
    }

    let first_hunk_id = active_files
        .iter()
        .flat_map(|f| f.hunks.iter())
        .map(|h| h.id.as_str())
        .find(|id| !id.is_empty())
        .unwrap_or("H1");
    let tip = format!(
        "Tip: `diffmap hunk {first_hunk_id}` for raw diff | `diffmap callers <symbol>` for full callers\n"
    );

    // Reserve tokens for header (~30), risks, noise line, and footer tip.
    let reserved =
        35 + estimate_tokens(&risks_section) + estimate_tokens(&noise_line) + estimate_tokens(&tip);

    let mut body = String::new();
    let mut used = reserved;
    let mut omitted = 0usize;

    for file in &active_files {
        let block = format_file_block(file);
        let cost = estimate_tokens(&block);
        if used + cost <= budget || (body.is_empty() && budget >= reserved) {
            body.push_str(&block);
            used += cost;
        } else {
            omitted += 1;
        }
    }

    let mut omit_line = String::new();
    if omitted > 0 {
        let suggested = (budget.max(400)) * 2;
        let _ = writeln!(
            omit_line,
            "... {omitted} lower-priority file(s) omitted to fit budget ({budget} tok). Run `diffmap --budget {suggested}` or `diffmap hunk <ID>`."
        );
    }

    // 2-pass header so reported token count matches the exact rendered output
    let tail = format!("{risks_section}\n{body}{omit_line}{noise_line}{tip}");
    let approx_total = 30 + estimate_tokens(&tail);
    let pct_fn = |compact: usize, raw: usize| -> f64 {
        if raw == 0 {
            0.0
        } else {
            ((raw as f64 - compact as f64) / raw as f64 * 100.0).clamp(-999.0, 99.9)
        }
    };

    let make_header = |compact_tok: usize| -> String {
        let pct = pct_fn(compact_tok, analysis.raw_diff_tokens);
        format!(
            "DIFFMAP {} | {} files (+{} -{}) | ~{} -> ~{} tok ({:.0}% saved)\n",
            analysis.label,
            analysis.files.len(),
            analysis.total_additions,
            analysis.total_deletions,
            analysis.raw_diff_tokens,
            compact_tok,
            pct
        )
    };

    let pass1 = format!("{}{}", make_header(approx_total), tail);
    let exact_tok = estimate_tokens(&pass1);
    format!("{}{}", make_header(exact_tok), tail)
}

pub fn render_json(analysis: &DiffAnalysis) -> String {
    serde_json::to_string_pretty(analysis).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
}

pub fn render_hunk(analysis: &DiffAnalysis, id: &str) -> Result<String, String> {
    let target = id.trim().to_ascii_uppercase();
    for file in &analysis.files {
        for hunk in &file.hunks {
            if hunk.id.eq_ignore_ascii_case(&target) {
                let mut out = String::new();
                let _ = writeln!(out, "{} — {} ({})", hunk.id, file.path, file.layer);
                if !hunk.symbols.is_empty() {
                    let syms: Vec<String> = hunk
                        .symbols
                        .iter()
                        .map(|s| format!("{} {} [{}]", s.kind, s.name, s.change))
                        .collect();
                    let _ = writeln!(out, "Symbols: {}", syms.join(", "));
                }
                out.push_str(&hunk.raw);
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                return Ok(out);
            }
        }
    }
    Err(format!("hunk '{id}' not found"))
}

pub fn render_callers(analysis: &DiffAnalysis, query: &str) -> String {
    let q = query.trim().to_ascii_lowercase();
    let mut out = String::new();
    let mut found = false;

    for file in &analysis.files {
        let path_match = file.path.to_ascii_lowercase().contains(&q);
        let sym_match = file
            .symbols
            .iter()
            .any(|s| s.name.to_ascii_lowercase().contains(&q));
        let caller_match = file
            .callers
            .iter()
            .any(|c| c.matched.to_ascii_lowercase().contains(&q));
        if path_match || sym_match || caller_match {
            found = true;
            let _ = writeln!(out, "{} ({} callers):", file.path, file.callers.len());
            if file.callers.is_empty() {
                let _ = writeln!(out, "  (no external callers found)");
            } else {
                for c in &file.callers {
                    let _ = writeln!(
                        out,
                        "  {}:{}  (matched `{}`)",
                        c.caller_file, c.line, c.matched
                    );
                }
            }
        }
    }

    if !found {
        return format!("No callers found matching '{query}'.\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::assign_hunk_ids;
    use crate::model::{CallerRef, DiffHunk, Layer, RiskFlag, RiskKind};

    fn sample_analysis() -> DiffAnalysis {
        let mut files = Vec::new();
        for i in 0..8 {
            let is_high = i == 0;
            files.push(DiffFile {
                path: format!("src/module_{i}.rs"),
                old_path: None,
                status: FileStatus::Modified,
                language: "rust".to_string(),
                layer: Layer::Core,
                is_noise: false,
                additions: 20,
                deletions: 5,
                hunks: vec![DiffHunk {
                    id: String::new(),
                    file_path: format!("src/module_{i}.rs"),
                    old_start: 1,
                    old_count: 5,
                    new_start: 1,
                    new_count: 20,
                    header: "@@ -1,5 +1,20 @@".to_string(),
                    lines: Vec::new(),
                    raw: "@@ -1,5 +1,20 @@\n-old\n+new\n".to_string(),
                    symbols: Vec::new(),
                }],
                symbols: Vec::new(),
                callers: vec![CallerRef {
                    caller_file: "src/main.rs".to_string(),
                    line: 12,
                    matched: format!("module_{i}"),
                }],
                risks: if is_high {
                    vec![RiskFlag {
                        kind: RiskKind::SecuritySensitive,
                        severity: RiskSeverity::High,
                        file: format!("src/module_{i}.rs"),
                        detail: "auth".to_string(),
                    }]
                } else {
                    Vec::new()
                },
                raw_tokens: 400,
            });
        }
        files.push(DiffFile {
            path: "Cargo.lock".to_string(),
            old_path: None,
            status: FileStatus::Modified,
            language: "toml".to_string(),
            layer: Layer::Config,
            is_noise: true,
            additions: 400,
            deletions: 100,
            hunks: Vec::new(),
            symbols: Vec::new(),
            callers: Vec::new(),
            risks: Vec::new(),
            raw_tokens: 3000,
        });
        assign_hunk_ids(&mut files);
        let risks = vec![RiskFlag {
            kind: RiskKind::SecuritySensitive,
            severity: RiskSeverity::High,
            file: "src/module_0.rs".to_string(),
            detail: "auth".to_string(),
        }];
        DiffAnalysis {
            label: "main..HEAD".to_string(),
            repo_root: None,
            files,
            risks,
            total_additions: 560,
            total_deletions: 140,
            raw_diff_tokens: 6200,
            compact_tokens: 0,
            saved_pct: 0.0,
        }
    }

    #[test]
    fn tight_budget_preserves_risks_collapses_noise_and_omits_tail() {
        let a = sample_analysis();
        let out = render_compact(&a, 200);
        assert!(out.contains("SECURITY_SENSITIVE"));
        assert!(out.contains("[NOISE] 1 collapsed: Cargo.lock"));
        assert!(out.contains("omitted to fit budget"));
    }

    #[test]
    fn render_hunk_and_callers_work() {
        let a = sample_analysis();
        let hunk = render_hunk(&a, "h1").unwrap();
        assert!(hunk.contains("H1 — src/module_0.rs"));
        assert!(hunk.contains("+new"));
        assert!(render_hunk(&a, "H999").is_err());

        let callers = render_callers(&a, "module_0");
        assert!(callers.contains("src/main.rs:12"));
    }
}
