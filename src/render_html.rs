use crate::model::DiffAnalysis;
use serde::Serialize;

const TEMPLATE: &str = include_str!("templates/report.html");
const PLACEHOLDER: &str = "/*__DIFFMAP_DATA__*/";

#[derive(Serialize)]
struct HtmlPayload<'a> {
    analysis: &'a DiffAnalysis,
    compact_text: &'a str,
}

fn escape_json_for_script(json: &str) -> String {
    json.replace("</", "<\\/")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029")
}

pub fn render_html(analysis: &DiffAnalysis, compact_text: &str) -> String {
    let payload = HtmlPayload {
        analysis,
        compact_text,
    };
    let raw_json = serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string());
    let safe_json = escape_json_for_script(&raw_json);
    TEMPLATE.replace(PLACEHOLDER, &safe_json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{DiffFile, DiffHunk, FileStatus, Layer};

    #[test]
    fn renders_self_contained_html_and_escapes_script_injection() {
        let evil = "</script><img src=x onerror=alert(1)>\u{2028}";
        let analysis = DiffAnalysis {
            label: "HEAD~1..HEAD".to_string(),
            repo_root: None,
            files: vec![DiffFile {
                path: "src/xss.rs".to_string(),
                old_path: None,
                status: FileStatus::Modified,
                language: "rust".to_string(),
                layer: Layer::Core,
                is_noise: false,
                additions: 1,
                deletions: 0,
                hunks: vec![DiffHunk {
                    id: "H1".to_string(),
                    file_path: "src/xss.rs".to_string(),
                    old_start: 1,
                    old_count: 1,
                    new_start: 1,
                    new_count: 2,
                    header: "@@ -1 +1,2 @@".to_string(),
                    lines: Vec::new(),
                    raw: evil.to_string(),
                    symbols: Vec::new(),
                }],
                symbols: Vec::new(),
                callers: Vec::new(),
                risks: Vec::new(),
                raw_tokens: 20,
            }],
            risks: Vec::new(),
            total_additions: 1,
            total_deletions: 0,
            raw_diff_tokens: 20,
            compact_tokens: 10,
            saved_pct: 50.0,
        };

        let html = render_html(&analysis, "DIFFMAP");
        assert!(html.contains("<!DOCTYPE html>"));
        assert!(html.contains("src/xss.rs"));
        assert!(!html.contains("<script src=\"http"));
        assert!(!html.contains("<link rel=\"stylesheet\" href=\"http"));
        assert!(!html.contains("</script><img src=x onerror=alert(1)>"));
        assert!(html.contains("<\\/script><img"));
        assert!(html.contains("\\u2028"));
    }
}
