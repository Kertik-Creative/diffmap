use crate::model::{DiffFile, DiffHunk, DiffLine, DiffLineKind, DiffSource, FileStatus, Layer};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn resolve_repo_root(start: Option<&Path>) -> Result<PathBuf, String> {
    let mut cmd = Command::new("git");
    if let Some(dir) = start {
        cmd.current_dir(dir);
    }
    cmd.args(["rev-parse", "--show-toplevel"]);
    let out = cmd
        .output()
        .map_err(|e| format!("failed to run git rev-parse: {e}"))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("not a git repository: {}", stderr.trim()));
    }
    let root = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(PathBuf::from(root))
}

fn git_diff_cmd(repo_root: &Path, args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .current_dir(repo_root)
        .args(args)
        .output()
        .map_err(|e| format!("failed to run git {:?}: {e}", args))?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr);
        return Err(format!("git {:?} failed: {}", args, stderr.trim()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn git_rev_exists(repo_root: &Path, rev: &str) -> bool {
    Command::new("git")
        .current_dir(repo_root)
        .args(["rev-parse", "--verify", "--quiet", rev])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Loads the raw unified diff text, a human-readable label, and an optional base git revision
/// used for reading the "old" side of modified files.
pub fn load_raw_diff(
    repo_root: &Path,
    source: &DiffSource,
) -> Result<(String, String, Option<String>), String> {
    match source {
        DiffSource::WorkingTree => {
            if git_rev_exists(repo_root, "HEAD") {
                let raw = git_diff_cmd(repo_root, &["diff", "--no-color", "HEAD"])?;
                if !raw.trim().is_empty() {
                    return Ok((raw, "working-tree".to_string(), Some("HEAD".to_string())));
                }
                // Clean working tree: try diffing against main/master automatically.
                for base in ["main", "master"] {
                    if git_rev_exists(repo_root, base) {
                        let range = format!("{base}...HEAD");
                        let raw = git_diff_cmd(repo_root, &["diff", "--no-color", &range])?;
                        if !raw.trim().is_empty() {
                            return Ok((raw, range, Some(base.to_string())));
                        }
                    }
                }
                Ok((
                    String::new(),
                    "working-tree".to_string(),
                    Some("HEAD".to_string()),
                ))
            } else {
                let raw = git_diff_cmd(repo_root, &["diff", "--no-color"])?;
                Ok((raw, "working-tree".to_string(), None))
            }
        }
        DiffSource::Staged => {
            let raw = git_diff_cmd(repo_root, &["diff", "--no-color", "--cached"])?;
            let base = if git_rev_exists(repo_root, "HEAD") {
                Some("HEAD".to_string())
            } else {
                None
            };
            Ok((raw, "staged".to_string(), base))
        }
        DiffSource::Range(range) => {
            let raw = git_diff_cmd(repo_root, &["diff", "--no-color", range])?;
            let base = split_range(range).0.map(|s| s.to_string());
            Ok((raw, range.clone(), base))
        }
        DiffSource::Pr(num) => {
            let out = Command::new("gh")
                .current_dir(repo_root)
                .args(["pr", "diff", &num.to_string()])
                .output()
                .map_err(|e| format!("failed to run gh pr diff: {e}"))?;
            if !out.status.success() {
                let stderr = String::from_utf8_lossy(&out.stderr);
                return Err(format!("gh pr diff {num} failed: {}", stderr.trim()));
            }
            let raw = String::from_utf8_lossy(&out.stdout).into_owned();
            Ok((raw, format!("PR #{num}"), None))
        }
        DiffSource::Stdin => {
            let mut raw = String::new();
            std::io::stdin()
                .read_to_string(&mut raw)
                .map_err(|e| format!("failed to read stdin: {e}"))?;
            Ok((raw, "stdin".to_string(), None))
        }
    }
}

pub fn split_range(range: &str) -> (Option<&str>, Option<&str>) {
    if let Some((l, r)) = range.split_once("...") {
        let l = if l.is_empty() { None } else { Some(l) };
        let r = if r.is_empty() { None } else { Some(r) };
        (l, r)
    } else if let Some((l, r)) = range.split_once("..") {
        let l = if l.is_empty() { None } else { Some(l) };
        let r = if r.is_empty() { None } else { Some(r) };
        (l, r)
    } else {
        (Some(range), None)
    }
}

fn git_show(repo_root: &Path, rev: &str, path: &str) -> Option<String> {
    let spec = format!("{rev}:{path}");
    let out = Command::new("git")
        .current_dir(repo_root)
        .args(["show", &spec])
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        None
    }
}

pub fn read_file_versions(
    repo_root: &Path,
    file: &DiffFile,
    base_rev: Option<&str>,
    source: &DiffSource,
) -> (Option<String>, Option<String>) {
    if matches!(file.status, FileStatus::Binary) {
        return (None, None);
    }

    let old_path = file.old_path.as_deref().unwrap_or(&file.path);
    let old_src = match file.status {
        FileStatus::Added => None,
        _ => base_rev.and_then(|rev| git_show(repo_root, rev, old_path)),
    };

    let new_src = match file.status {
        FileStatus::Deleted => None,
        _ => match source {
            DiffSource::Range(range) => {
                if let Some(new_rev) = split_range(range).1 {
                    git_show(repo_root, new_rev, &file.path)
                } else {
                    std::fs::read_to_string(repo_root.join(&file.path)).ok()
                }
            }
            DiffSource::Staged => git_show(repo_root, "", &file.path)
                .or_else(|| std::fs::read_to_string(repo_root.join(&file.path)).ok()),
            _ => std::fs::read_to_string(repo_root.join(&file.path)).ok(),
        },
    };

    (old_src, new_src)
}

fn parse_diff_git_paths(line: &str) -> (String, String) {
    let rest = line.strip_prefix("diff --git ").unwrap_or(line);
    // Handle standard `a/<old> b/<new>` (including quoted paths rarely needed).
    if let Some((a, b)) = rest.split_once(" b/") {
        let old = a
            .strip_prefix("a/")
            .unwrap_or(a)
            .trim_matches('"')
            .to_string();
        let new = b.trim_matches('"').to_string();
        (old, new)
    } else {
        let s = rest.trim().to_string();
        (s.clone(), s)
    }
}

fn parse_hunk_range(token: &str) -> Option<(usize, usize)> {
    let stripped = token.trim_start_matches(['-', '+']);
    if let Some((start_s, count_s)) = stripped.split_once(',') {
        Some((start_s.parse().ok()?, count_s.parse().ok()?))
    } else {
        Some((stripped.parse().ok()?, 1))
    }
}

fn parse_hunk_header(line: &str) -> Option<(usize, usize, usize, usize)> {
    let rest = line.strip_prefix("@@ ")?;
    let (range_part, _) = rest.split_once(" @@")?;
    let mut parts = range_part.split_whitespace();
    let old_tok = parts.next()?;
    let new_tok = parts.next()?;
    let (old_start, old_count) = parse_hunk_range(old_tok)?;
    let (new_start, new_count) = parse_hunk_range(new_tok)?;
    Some((old_start, old_count, new_start, new_count))
}

fn strip_diff_prefix(path: &str) -> Option<String> {
    let trimmed = path.trim();
    if trimmed == "/dev/null" {
        None
    } else if let Some(s) = trimmed.strip_prefix("a/") {
        Some(s.to_string())
    } else if let Some(s) = trimmed.strip_prefix("b/") {
        Some(s.to_string())
    } else {
        Some(trimmed.to_string())
    }
}

pub fn parse_unified_diff(raw: &str) -> Vec<DiffFile> {
    let mut files: Vec<DiffFile> = Vec::new();
    let mut current: Option<DiffFile> = None;
    let mut cur_hunk: Option<DiffHunk> = None;
    let mut old_cursor: usize = 0;
    let mut new_cursor: usize = 0;

    let flush_hunk = |file: &mut DiffFile, hunk_opt: &mut Option<DiffHunk>| {
        if let Some(mut h) = hunk_opt.take() {
            if h.raw.ends_with('\n') {
                h.raw.pop();
            }
            file.hunks.push(h);
        }
    };

    let flush_file = |files: &mut Vec<DiffFile>,
                      file_opt: &mut Option<DiffFile>,
                      hunk_opt: &mut Option<DiffHunk>| {
        if let Some(mut f) = file_opt.take() {
            flush_hunk(&mut f, hunk_opt);
            files.push(f);
        }
    };

    for line in raw.lines() {
        if line.starts_with("diff --git ") {
            flush_file(&mut files, &mut current, &mut cur_hunk);
            let (old_p, new_p) = parse_diff_git_paths(line);
            current = Some(DiffFile {
                path: new_p,
                old_path: if old_p.is_empty() { None } else { Some(old_p) },
                status: FileStatus::Modified,
                language: "other".to_string(),
                layer: Layer::Other,
                is_noise: false,
                additions: 0,
                deletions: 0,
                hunks: Vec::new(),
                symbols: Vec::new(),
                callers: Vec::new(),
                risks: Vec::new(),
                raw_tokens: 0,
            });
            continue;
        }

        let Some(file) = current.as_mut() else {
            continue;
        };

        if line.starts_with("@@ ") {
            flush_hunk(file, &mut cur_hunk);
            if let Some((os, oc, ns, nc)) = parse_hunk_header(line) {
                old_cursor = os;
                new_cursor = ns;
                cur_hunk = Some(DiffHunk {
                    id: String::new(),
                    file_path: file.path.clone(),
                    old_start: os,
                    old_count: oc,
                    new_start: ns,
                    new_count: nc,
                    header: line.to_string(),
                    lines: Vec::new(),
                    raw: format!("{line}\n"),
                    symbols: Vec::new(),
                });
            }
            continue;
        }

        if let Some(hunk) = cur_hunk.as_mut() {
            if let Some(content) = line.strip_prefix('+') {
                hunk.lines.push(DiffLine {
                    kind: DiffLineKind::Added,
                    old_line: None,
                    new_line: Some(new_cursor),
                    content: content.to_string(),
                });
                new_cursor += 1;
                file.additions += 1;
                hunk.raw.push_str(line);
                hunk.raw.push('\n');
            } else if let Some(content) = line.strip_prefix('-') {
                hunk.lines.push(DiffLine {
                    kind: DiffLineKind::Removed,
                    old_line: Some(old_cursor),
                    new_line: None,
                    content: content.to_string(),
                });
                old_cursor += 1;
                file.deletions += 1;
                hunk.raw.push_str(line);
                hunk.raw.push('\n');
            } else if let Some(content) = line.strip_prefix(' ') {
                hunk.lines.push(DiffLine {
                    kind: DiffLineKind::Context,
                    old_line: Some(old_cursor),
                    new_line: Some(new_cursor),
                    content: content.to_string(),
                });
                old_cursor += 1;
                new_cursor += 1;
                hunk.raw.push_str(line);
                hunk.raw.push('\n');
            } else if line.starts_with("\\ No newline") {
                hunk.raw.push_str(line);
                hunk.raw.push('\n');
            }
            continue;
        }

        // File-level metadata lines before first hunk
        if line.starts_with("new file mode ") {
            file.status = FileStatus::Added;
            file.old_path = None;
        } else if line.starts_with("deleted file mode ") {
            file.status = FileStatus::Deleted;
        } else if let Some(from) = line.strip_prefix("rename from ") {
            let from = from.trim().to_string();
            file.old_path = Some(from.clone());
            file.status = FileStatus::Renamed { from };
        } else if let Some(to) = line.strip_prefix("rename to ") {
            file.path = to.trim().to_string();
        } else if line.starts_with("Binary files ") || line == "GIT binary patch" {
            file.status = FileStatus::Binary;
        } else if let Some(p) = line.strip_prefix("--- ") {
            if p.trim() == "/dev/null" {
                file.status = FileStatus::Added;
                file.old_path = None;
            } else if let Some(stripped) = strip_diff_prefix(p) {
                file.old_path = Some(stripped);
            }
        } else if let Some(p) = line.strip_prefix("+++ ") {
            if p.trim() == "/dev/null" {
                file.status = FileStatus::Deleted;
            } else if let Some(stripped) = strip_diff_prefix(p) {
                file.path = stripped;
            }
        }
    }

    flush_file(&mut files, &mut current, &mut cur_hunk);
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_empty_diff() {
        assert!(parse_unified_diff("").is_empty());
        assert!(parse_unified_diff("\n  \n").is_empty());
    }

    #[test]
    fn parses_multi_file_new_deleted_renamed_binary_and_single_line_hunk() {
        let raw = r#"diff --git a/src/auth.rs b/src/auth.rs
index 1111111..2222222 100644
--- a/src/auth.rs
+++ b/src/auth.rs
@@ -1 +1 @@
-pub fn verify(tok: &str) -> bool {
+pub fn verify(tok: &str, leeway: u64) -> bool {
diff --git a/src/new.rs b/src/new.rs
new file mode 100644
index 0000000..3333333
--- /dev/null
+++ b/src/new.rs
@@ -0,0 +1,2 @@
+pub fn hello() {}
+pub fn world() {}
diff --git a/src/old.rs b/src/old.rs
deleted file mode 100644
index 4444444..0000000
--- a/src/old.rs
+++ /dev/null
@@ -1,2 +0,0 @@
-fn bye() {}
-fn gone() {}
diff --git a/src/a.rs b/src/b.rs
similarity index 100%
rename from src/a.rs
rename to src/b.rs
diff --git a/assets/logo.png b/assets/logo.png
new file mode 100644
index 0000000..5555555
Binary files /dev/null and b/assets/logo.png differ
"#;
        let files = parse_unified_diff(raw);
        assert_eq!(files.len(), 5);

        assert_eq!(files[0].path, "src/auth.rs");
        assert_eq!(files[0].status, FileStatus::Modified);
        assert_eq!(files[0].additions, 1);
        assert_eq!(files[0].deletions, 1);
        assert_eq!(files[0].hunks.len(), 1);
        assert_eq!(files[0].hunks[0].old_start, 1);
        assert_eq!(files[0].hunks[0].old_count, 1);
        assert_eq!(files[0].hunks[0].new_start, 1);
        assert_eq!(files[0].hunks[0].new_count, 1);

        assert_eq!(files[1].path, "src/new.rs");
        assert_eq!(files[1].status, FileStatus::Added);
        assert_eq!(files[1].additions, 2);
        assert_eq!(files[1].deletions, 0);

        assert_eq!(files[2].path, "src/old.rs");
        assert_eq!(files[2].status, FileStatus::Deleted);
        assert_eq!(files[2].deletions, 2);

        assert_eq!(files[3].path, "src/b.rs");
        assert_eq!(
            files[3].status,
            FileStatus::Renamed {
                from: "src/a.rs".to_string()
            }
        );

        assert_eq!(files[4].path, "assets/logo.png");
        assert_eq!(files[4].status, FileStatus::Binary);
    }

    #[test]
    fn split_range_handles_dots() {
        assert_eq!(split_range("main...HEAD"), (Some("main"), Some("HEAD")));
        assert_eq!(split_range("HEAD~1..HEAD"), (Some("HEAD~1"), Some("HEAD")));
        assert_eq!(split_range("HEAD~2"), (Some("HEAD~2"), None));
    }
}
