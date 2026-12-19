use clap::{Parser, Subcommand};
use diffmap::mcp::run_mcp_stdio;
use diffmap::model::DiffSource;
use diffmap::render_compact::{render_callers, render_hunk, render_json};
use diffmap::render_html::render_html;
use diffmap::{analyze, AnalyzeOptions};
use std::path::PathBuf;
use std::process::Command;

#[derive(Parser)]
#[command(
    name = "diffmap",
    version,
    about = "Deterministic blast-radius review maps and token-budgeted diff compression"
)]
struct Cli {
    /// Git revision range (e.g. main...HEAD, HEAD~2..HEAD) or "-" for stdin
    range: Option<String>,

    /// Analyze staged changes
    #[arg(long)]
    staged: bool,

    /// Analyze a GitHub pull request via `gh pr diff`
    #[arg(long)]
    pr: Option<u64>,

    /// Emit compact token-budgeted map (default output)
    #[arg(long)]
    compact: bool,

    /// Emit structured JSON analysis
    #[arg(long)]
    json: bool,

    /// Target token budget for compact output
    #[arg(long, default_value_t = 1200)]
    budget: usize,

    /// Write a self-contained interactive HTML review map to PATH
    #[arg(long)]
    html: Option<PathBuf>,

    /// Write an interactive HTML review map to a temp file and open it in the browser
    #[arg(long)]
    open: bool,

    /// Repository path (defaults to current directory)
    #[arg(long)]
    repo: Option<PathBuf>,

    /// Skip repo-wide blast-radius caller scan
    #[arg(long)]
    no_graph: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand)]
enum Commands {
    /// Print the raw unified diff for a specific hunk ID (e.g. H1)
    Hunk {
        id: String,
        range: Option<String>,
        #[arg(long)]
        staged: bool,
        #[arg(long)]
        pr: Option<u64>,
        #[arg(long)]
        repo: Option<PathBuf>,
    },
    /// List repo callers/importers matching a symbol or file path
    Callers {
        query: String,
        range: Option<String>,
        #[arg(long)]
        staged: bool,
        #[arg(long)]
        pr: Option<u64>,
        #[arg(long)]
        repo: Option<PathBuf>,
    },
    /// Run zero-dependency stdio MCP server
    Mcp {
        #[arg(long)]
        repo: Option<PathBuf>,
    },
}

fn resolve_source(range: Option<String>, staged: bool, pr: Option<u64>) -> DiffSource {
    if let Some(num) = pr {
        DiffSource::Pr(num)
    } else if staged {
        DiffSource::Staged
    } else if let Some(r) = range {
        if r == "-" {
            DiffSource::Stdin
        } else {
            DiffSource::Range(r)
        }
    } else {
        DiffSource::WorkingTree
    }
}

fn open_in_browser(path: &PathBuf) {
    #[cfg(target_os = "macos")]
    let _ = Command::new("open").arg(path).spawn();
    #[cfg(target_os = "linux")]
    let _ = Command::new("xdg-open").arg(path).spawn();
    #[cfg(target_os = "windows")]
    let _ = Command::new("cmd")
        .args(["/C", "start", ""])
        .arg(path)
        .spawn();
}

fn main() {
    let cli = Cli::parse();

    let result = match cli.command {
        Some(Commands::Mcp { repo }) => {
            if let Err(e) = run_mcp_stdio(repo.or(cli.repo)) {
                eprintln!("mcp error: {e}");
                std::process::exit(1);
            }
            return;
        }
        Some(Commands::Hunk {
            id,
            range,
            staged,
            pr,
            repo,
        }) => {
            let opts = AnalyzeOptions {
                repo: repo.or(cli.repo),
                source: resolve_source(range, staged, pr),
                budget: cli.budget,
                no_graph: cli.no_graph,
            };
            analyze(&opts)
                .and_then(|(a, _)| render_hunk(&a, &id))
                .map(|out| {
                    print!("{out}");
                })
        }
        Some(Commands::Callers {
            query,
            range,
            staged,
            pr,
            repo,
        }) => {
            let opts = AnalyzeOptions {
                repo: repo.or(cli.repo),
                source: resolve_source(range, staged, pr),
                budget: cli.budget,
                no_graph: false,
            };
            analyze(&opts).map(|(a, _)| {
                print!("{}", render_callers(&a, &query));
            })
        }
        None => {
            let opts = AnalyzeOptions {
                repo: cli.repo,
                source: resolve_source(cli.range, cli.staged, cli.pr),
                budget: cli.budget,
                no_graph: cli.no_graph,
            };
            analyze(&opts).and_then(|(analysis, compact)| {
                if cli.json {
                    println!("{}", render_json(&analysis));
                } else if let Some(path) = cli.html {
                    let html = render_html(&analysis, &compact);
                    std::fs::write(&path, html)
                        .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
                    eprintln!(
                        "Wrote interactive review map to {} ({} files, ~{} -> ~{} tok, {:.0}% saved)",
                        path.display(),
                        analysis.files.len(),
                        analysis.raw_diff_tokens,
                        analysis.compact_tokens,
                        analysis.saved_pct
                    );
                } else if cli.open {
                    let path = std::env::temp_dir().join("diffmap-report.html");
                    let html = render_html(&analysis, &compact);
                    std::fs::write(&path, html)
                        .map_err(|e| format!("failed to write {}: {e}", path.display()))?;
                    open_in_browser(&path);
                    eprintln!(
                        "Opened review map at {} ({} files, ~{} -> ~{} tok, {:.0}% saved)",
                        path.display(),
                        analysis.files.len(),
                        analysis.raw_diff_tokens,
                        analysis.compact_tokens,
                        analysis.saved_pct
                    );
                } else {
                    print!("{compact}");
                    if !compact.ends_with('\n') {
                        println!();
                    }
                }
                Ok(())
            })
        }
    };

    if let Err(e) = result {
        eprintln!("diffmap error: {e}");
        std::process::exit(1);
    }
}
