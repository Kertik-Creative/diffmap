use crate::model::{CallerRef, DiffFile};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::process::Command;

const MAX_SCAN_BYTES: u64 = 512 * 1024;
const MAX_CALLERS_PER_FILE: usize = 50;

const GENERIC_STEMS: &[&str] = &[
    "mod", "index", "main", "lib", "init", "__init__", "utils", "util", "types", "helpers",
    "common", "config", "errors", "error", "app", "test", "tests",
];

fn list_repo_files(repo_root: &Path) -> Vec<String> {
    let out = Command::new("git")
        .current_dir(repo_root)
        .args(["ls-files"])
        .output();
    if let Ok(o) = out {
        if o.status.success() {
            return String::from_utf8_lossy(&o.stdout)
                .lines()
                .map(|s| s.to_string())
                .filter(|s| !s.is_empty())
                .collect();
        }
    }
    let mut files = Vec::new();
    walk_dir(repo_root, repo_root, &mut files);
    files
}

fn walk_dir(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        if matches!(
            name_s.as_ref(),
            ".git" | "target" | "node_modules" | "dist" | "build" | ".next" | "__pycache__"
        ) {
            continue;
        }
        if path.is_dir() {
            walk_dir(root, &path, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn is_skippable_scan_file(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let skip_ext = [
        ".lock", ".png", ".jpg", ".jpeg", ".gif", ".webp", ".ico", ".svg", ".pdf", ".zip", ".tar",
        ".gz", ".wasm", ".bin", ".exe", ".dylib", ".so", ".a", ".o", ".min.js", ".min.css",
        ".snap", ".map",
    ];
    if skip_ext.iter().any(|e| lower.ends_with(e)) {
        return true;
    }
    let fname = Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    matches!(
        fname.as_str(),
        "cargo.lock"
            | "package-lock.json"
            | "pnpm-lock.yaml"
            | "yarn.lock"
            | "poetry.lock"
            | "uv.lock"
            | "go.sum"
    )
}

fn is_word_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn contains_whole_word(line: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let bytes = line.as_bytes();
    let nlen = needle.len();
    let mut start = 0;
    while let Some(pos) = line[start..].find(needle) {
        let abs = start + pos;
        let left_ok = abs == 0 || !is_word_char(bytes[abs - 1]);
        let right_idx = abs + nlen;
        let right_ok = right_idx >= bytes.len() || !is_word_char(bytes[right_idx]);
        if left_ok && right_ok {
            return true;
        }
        start = abs + 1;
        if start >= line.len() {
            break;
        }
    }
    false
}

fn build_needles(file: &DiffFile) -> Vec<String> {
    let mut needles = Vec::new();
    let mut seen = HashSet::new();

    if let Some(stem) = Path::new(&file.path).file_stem().and_then(|s| s.to_str()) {
        let lower = stem.to_ascii_lowercase();
        if stem.len() >= 4
            && !GENERIC_STEMS.contains(&lower.as_str())
            && seen.insert(stem.to_string())
        {
            needles.push(stem.to_string());
        }
    }

    for sym in &file.symbols {
        if sym.is_public && sym.name.len() >= 4 && seen.insert(sym.name.clone()) {
            needles.push(sym.name.clone());
        }
    }

    needles
}

pub fn compute_blast_radius(repo_root: &Path, files: &mut [DiffFile]) {
    let targets: Vec<(usize, String, Vec<String>)> = files
        .iter()
        .enumerate()
        .filter(|(_, f)| !f.is_noise)
        .filter_map(|(idx, f)| {
            let needles = build_needles(f);
            if needles.is_empty() {
                None
            } else {
                Some((idx, f.path.clone(), needles))
            }
        })
        .collect();

    if targets.is_empty() {
        return;
    }

    let tracked = list_repo_files(repo_root);
    let candidate_files: Vec<String> = tracked
        .into_iter()
        .filter(|p| !is_skippable_scan_file(p))
        .collect();

    let hits: Vec<(usize, CallerRef)> = candidate_files
        .par_iter()
        .flat_map_iter(|rel_path| {
            let full = repo_root.join(rel_path);
            let meta = match std::fs::metadata(&full) {
                Ok(m) if m.is_file() && m.len() <= MAX_SCAN_BYTES => m,
                _ => return Vec::new(),
            };
            let _ = meta;
            let content = match std::fs::read_to_string(&full) {
                Ok(c) => c,
                Err(_) => return Vec::new(),
            };

            let mut local_hits = Vec::new();
            let mut matched_target: HashSet<usize> = HashSet::new();

            for (line_idx, line) in content.lines().enumerate() {
                if matched_target.len() == targets.len() {
                    break;
                }
                for (target_idx, target_path, needles) in &targets {
                    if rel_path == target_path || matched_target.contains(target_idx) {
                        continue;
                    }
                    // Fast substring pre-check before whole-word check
                    for needle in needles {
                        if line.contains(needle.as_str()) && contains_whole_word(line, needle) {
                            matched_target.insert(*target_idx);
                            local_hits.push((
                                *target_idx,
                                CallerRef {
                                    caller_file: rel_path.clone(),
                                    line: line_idx + 1,
                                    matched: needle.clone(),
                                },
                            ));
                            break;
                        }
                    }
                }
            }
            local_hits
        })
        .collect();

    let mut grouped: HashMap<usize, Vec<CallerRef>> = HashMap::new();
    for (idx, cref) in hits {
        grouped.entry(idx).or_default().push(cref);
    }

    for (idx, mut refs) in grouped {
        refs.sort_by(|a, b| a.caller_file.cmp(&b.caller_file).then(a.line.cmp(&b.line)));
        refs.dedup_by(|a, b| a.caller_file == b.caller_file);
        refs.truncate(MAX_CALLERS_PER_FILE);
        files[idx].callers = refs;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::parse_unified_diff;
    use crate::lang::analyze_file_symbols;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn finds_exact_callers_and_avoids_substrings() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("diffmap_graph_test_{nanos}"));
        fs::create_dir_all(dir.join("src")).unwrap();
        fs::create_dir_all(dir.join("tests")).unwrap();

        fs::write(
            dir.join("src/token.rs"),
            "pub fn verify_jwt(t: &str) -> bool { !t.is_empty() }\n",
        )
        .unwrap();
        fs::write(
            dir.join("src/middleware.rs"),
            "use crate::token::verify_jwt;\npub fn check(t: &str) -> bool { verify_jwt(t) }\n",
        )
        .unwrap();
        fs::write(
            dir.join("src/unrelated.rs"),
            "pub fn verify_jwt_extra_unrelated() { let my_token_val = 1; let _ = my_token_val; }\n",
        )
        .unwrap();
        fs::write(
            dir.join("tests/token_test.rs"),
            "#[test]\nfn works() { assert!(verify_jwt(\"abc\")); }\n",
        )
        .unwrap();

        Command::new("git")
            .current_dir(&dir)
            .args(["init"])
            .output()
            .unwrap();
        Command::new("git")
            .current_dir(&dir)
            .args(["add", "."])
            .output()
            .unwrap();

        let diff = r#"diff --git a/src/token.rs b/src/token.rs
--- a/src/token.rs
+++ b/src/token.rs
@@ -1 +1 @@
-pub fn verify_jwt(t: &str) -> bool { !t.is_empty() }
+pub fn verify_jwt(t: &str, leeway: u64) -> bool { !t.is_empty() && leeway < 60 }
"#;
        let mut files = parse_unified_diff(diff);
        analyze_file_symbols(
            &mut files[0],
            Some("pub fn verify_jwt(t: &str) -> bool { !t.is_empty() }\n"),
            Some("pub fn verify_jwt(t: &str, leeway: u64) -> bool { !t.is_empty() && leeway < 60 }\n"),
        );

        compute_blast_radius(&dir, &mut files);
        let caller_paths: Vec<&str> = files[0]
            .callers
            .iter()
            .map(|c| c.caller_file.as_str())
            .collect();
        assert!(caller_paths.contains(&"src/middleware.rs"));
        assert!(caller_paths.contains(&"tests/token_test.rs"));
        assert!(!caller_paths.contains(&"src/token.rs"));
        assert!(!caller_paths.contains(&"src/unrelated.rs"));

        let _ = fs::remove_dir_all(&dir);
    }
}
