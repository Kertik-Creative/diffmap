use crate::model::{DiffFile, RiskSeverity};

/// Fast, deterministic, code-calibrated token estimator.
/// Splits on whitespace and groups alphanumeric runs (~1 token per 4 chars) vs punctuation runs (~1 token each).
pub fn estimate_tokens(text: &str) -> usize {
    if text.is_empty() {
        return 0;
    }
    let mut tokens: usize = 0;
    let mut word_len: usize = 0;
    let mut in_punct = false;

    for ch in text.chars() {
        if ch.is_whitespace() {
            if word_len > 0 {
                tokens += word_len.div_ceil(4);
                word_len = 0;
            }
            in_punct = false;
        } else if ch.is_alphanumeric() || ch == '_' {
            word_len += 1;
            in_punct = false;
        } else {
            if word_len > 0 {
                tokens += word_len.div_ceil(4);
                word_len = 0;
            }
            if !in_punct {
                tokens += 1;
                in_punct = true;
            } else {
                // Separate distinct operators/delimiters gently
                tokens += 1;
            }
        }
    }
    if word_len > 0 {
        tokens += word_len.div_ceil(4);
    }
    tokens.max(1)
}

pub fn file_priority(file: &DiffFile) -> i64 {
    if file.is_noise {
        return -1000;
    }
    let high = file
        .risks
        .iter()
        .filter(|r| r.severity == RiskSeverity::High)
        .count() as i64;
    let med = file
        .risks
        .iter()
        .filter(|r| r.severity == RiskSeverity::Medium)
        .count() as i64;
    let callers = file.callers.len() as i64;
    let syms = file.symbols.len() as i64;
    let churn = (file.additions + file.deletions).min(200) as i64;

    high * 1000 + med * 300 + callers * 40 + syms * 25 + churn
}

/// Assigns deterministic hunk IDs (H1, H2, ...) ordered by file priority (highest risk & blast radius first).
pub fn assign_hunk_ids(files: &mut [DiffFile]) {
    let mut indices: Vec<usize> = (0..files.len()).collect();
    indices.sort_by(|&a, &b| {
        file_priority(&files[b])
            .cmp(&file_priority(&files[a]))
            .then_with(|| files[a].path.cmp(&files[b].path))
    });

    let mut next_id: usize = 1;
    for idx in indices {
        if files[idx].is_noise {
            continue;
        }
        for hunk in &mut files[idx].hunks {
            hunk.id = format!("H{next_id}");
            next_id += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{DiffHunk, FileStatus, Layer, RiskFlag, RiskKind};

    #[test]
    fn estimate_tokens_is_reasonable() {
        assert_eq!(estimate_tokens(""), 0);
        let code = "pub fn verify_jwt(token: &str, leeway: u64) -> Result<Claims, AuthError> { Ok(Claims {}) }";
        let tok = estimate_tokens(code);
        assert!((15..=45).contains(&tok), "got {tok}");
    }

    #[test]
    fn assigns_hunk_ids_by_priority() {
        let low = DiffFile {
            path: "docs/notes.md".to_string(),
            old_path: None,
            status: FileStatus::Modified,
            language: "markdown".to_string(),
            layer: Layer::Docs,
            is_noise: false,
            additions: 1,
            deletions: 0,
            hunks: vec![DiffHunk {
                id: String::new(),
                file_path: "docs/notes.md".to_string(),
                old_start: 1,
                old_count: 1,
                new_start: 1,
                new_count: 2,
                header: "@@ -1 +1,2 @@".to_string(),
                lines: Vec::new(),
                raw: String::new(),
                symbols: Vec::new(),
            }],
            symbols: Vec::new(),
            callers: Vec::new(),
            risks: Vec::new(),
            raw_tokens: 10,
        };
        let high = DiffFile {
            path: "src/auth.rs".to_string(),
            old_path: None,
            status: FileStatus::Modified,
            language: "rust".to_string(),
            layer: Layer::Core,
            is_noise: false,
            additions: 5,
            deletions: 2,
            hunks: vec![DiffHunk {
                id: String::new(),
                file_path: "src/auth.rs".to_string(),
                old_start: 1,
                old_count: 2,
                new_start: 1,
                new_count: 5,
                header: "@@ -1,2 +1,5 @@".to_string(),
                lines: Vec::new(),
                raw: String::new(),
                symbols: Vec::new(),
            }],
            symbols: Vec::new(),
            callers: Vec::new(),
            risks: vec![RiskFlag {
                kind: RiskKind::SecuritySensitive,
                severity: RiskSeverity::High,
                file: "src/auth.rs".to_string(),
                detail: "path matches 'auth'".to_string(),
            }],
            raw_tokens: 40,
        };
        let mut files = vec![low, high];
        assign_hunk_ids(&mut files);
        assert_eq!(files[1].hunks[0].id, "H1");
        assert_eq!(files[0].hunks[0].id, "H2");
    }
}
