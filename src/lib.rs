pub mod budget;
pub mod git;
pub mod graph;
pub mod lang;
pub mod mcp;
pub mod model;
pub mod render_compact;
pub mod render_html;
pub mod risk;

use budget::{assign_hunk_ids, estimate_tokens};
use git::{load_raw_diff, parse_unified_diff, read_file_versions, resolve_repo_root};
use graph::compute_blast_radius;
use lang::analyze_file_symbols;
use model::{DiffAnalysis, DiffSource};
use render_compact::render_compact;
use risk::evaluate_risks;
use std::path::PathBuf;

pub struct AnalyzeOptions {
    pub repo: Option<PathBuf>,
    pub source: DiffSource,
    pub budget: usize,
    pub no_graph: bool,
}

pub fn analyze(opts: &AnalyzeOptions) -> Result<(DiffAnalysis, String), String> {
    let repo_root = match opts.source {
        DiffSource::Stdin => resolve_repo_root(opts.repo.as_deref()).ok(),
        _ => Some(resolve_repo_root(opts.repo.as_deref())?),
    };

    let (raw_diff, label, base_rev) = match &opts.source {
        DiffSource::Stdin => {
            let dummy = PathBuf::from(".");
            load_raw_diff(&dummy, &opts.source)?
        }
        _ => load_raw_diff(repo_root.as_deref().unwrap(), &opts.source)?,
    };

    let raw_diff_tokens = estimate_tokens(&raw_diff);
    let mut files = parse_unified_diff(&raw_diff);

    for file in &mut files {
        let raw_file_text: String = file.hunks.iter().map(|h| h.raw.as_str()).collect();
        file.raw_tokens = estimate_tokens(&raw_file_text);

        if let Some(root) = repo_root.as_deref() {
            if !matches!(opts.source, DiffSource::Stdin) {
                let (old_src, new_src) =
                    read_file_versions(root, file, base_rev.as_deref(), &opts.source);
                analyze_file_symbols(file, old_src.as_deref(), new_src.as_deref());
            } else {
                file.language = lang::detect_language(&file.path).to_string();
            }
        } else {
            file.language = lang::detect_language(&file.path).to_string();
        }
    }

    if !opts.no_graph {
        if let Some(root) = repo_root.as_deref() {
            // Mark noise files before blast-radius scan so lockfiles are skipped.
            for file in &mut files {
                file.is_noise = risk::is_noise_file(&file.path);
            }
            compute_blast_radius(root, &mut files);
        }
    }

    let risks = evaluate_risks(&mut files);
    assign_hunk_ids(&mut files);

    let total_additions: usize = files.iter().map(|f| f.additions).sum();
    let total_deletions: usize = files.iter().map(|f| f.deletions).sum();

    let mut analysis = DiffAnalysis {
        label,
        repo_root: repo_root.map(|p| p.to_string_lossy().into_owned()),
        files,
        risks,
        total_additions,
        total_deletions,
        raw_diff_tokens,
        compact_tokens: 0,
        saved_pct: 0.0,
    };

    let compact = render_compact(&analysis, opts.budget);
    let compact_tokens = estimate_tokens(&compact);
    let saved_pct = if raw_diff_tokens == 0 {
        0.0
    } else {
        ((raw_diff_tokens as f64 - compact_tokens as f64) / raw_diff_tokens as f64 * 100.0)
            .clamp(-999.0, 99.9)
    };
    analysis.compact_tokens = compact_tokens;
    analysis.saved_pct = saved_pct;

    Ok((analysis, compact))
}
