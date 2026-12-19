use crate::model::{
    DiffFile, DiffLineKind, Layer, RiskFlag, RiskKind, RiskSeverity, SymbolChangeKind,
};
use std::collections::HashSet;
use std::path::Path;

const SECURITY_KEYWORDS: &[&str] = &[
    "auth",
    "jwt",
    "oauth",
    "crypto",
    "cipher",
    "token",
    "secret",
    "password",
    "passwd",
    "permission",
    "rbac",
    "acl",
    "csrf",
    "cors",
    "sanitize",
    ".github/workflows",
    "dockerfile",
    "migrations/",
];

pub fn classify_layer(path: &str) -> Layer {
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    let fname = Path::new(&lower)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");

    if lower.contains("/tests/")
        || lower.starts_with("tests/")
        || lower.contains("/__tests__/")
        || lower.starts_with("test/")
        || lower.contains("_test.")
        || lower.contains(".test.")
        || lower.contains(".spec.")
        || fname.starts_with("test_")
    {
        return Layer::Tests;
    }

    if lower.starts_with("docs/")
        || lower.contains("/docs/")
        || lower.ends_with(".md")
        || fname == "license"
        || fname == "changelog"
    {
        return Layer::Docs;
    }

    if lower.contains(".github/")
        || fname == "dockerfile"
        || fname == "cargo.toml"
        || fname == "cargo.lock"
        || fname == "package.json"
        || fname == "tsconfig.json"
        || fname.starts_with(".env")
        || lower.ends_with(".yaml")
        || lower.ends_with(".yml")
        || lower.ends_with(".toml")
        || lower.ends_with(".json")
    {
        return Layer::Config;
    }

    for kw in [
        "api/",
        "route",
        "handler",
        "controller",
        "endpoint",
        "grpc",
        "graphql",
        "middleware",
    ] {
        if lower.contains(kw) {
            return Layer::Api;
        }
    }

    for kw in [
        "db/",
        "sql",
        "migration",
        "schema",
        "model",
        "repo",
        "store",
        "database",
    ] {
        if lower.contains(kw) {
            return Layer::Data;
        }
    }

    for kw in [
        "ui/",
        "component",
        "view",
        "page",
        "template",
        "frontend",
        "web/",
        ".css",
        ".scss",
        ".html",
        ".tsx",
        ".jsx",
    ] {
        if lower.contains(kw) {
            return Layer::Ui;
        }
    }

    for kw in ["src/", "lib/", "core/", "pkg/", "internal/"] {
        if lower.starts_with(kw) || lower.contains(&format!("/{kw}")) {
            return Layer::Core;
        }
    }

    Layer::Other
}

pub fn is_noise_file(path: &str) -> bool {
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    let fname = Path::new(&lower)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("");

    if matches!(
        fname,
        "cargo.lock"
            | "package-lock.json"
            | "pnpm-lock.yaml"
            | "yarn.lock"
            | "poetry.lock"
            | "uv.lock"
            | "go.sum"
            | "gemfile.lock"
    ) {
        return true;
    }

    if lower.ends_with(".min.js")
        || lower.ends_with(".min.css")
        || lower.ends_with(".snap")
        || lower.ends_with(".pb.go")
        || lower.contains(".generated.")
        || lower.contains("/dist/")
        || lower.starts_with("dist/")
        || lower.contains("/build/")
        || lower.starts_with("build/")
    {
        return true;
    }

    false
}

fn is_security_sensitive(file: &DiffFile) -> Option<String> {
    let lower_path = file.path.to_ascii_lowercase().replace('\\', "/");
    for kw in SECURITY_KEYWORDS {
        if lower_path.contains(kw) {
            return Some(format!("path matches '{kw}'"));
        }
    }
    for sym in &file.symbols {
        let s = sym.name.to_ascii_lowercase();
        for kw in SECURITY_KEYWORDS {
            if kw.len() >= 4 && !kw.contains('/') && s.contains(kw) {
                return Some(format!("symbol '{}' matches '{kw}'", sym.name));
            }
        }
    }
    None
}

fn has_deleted_test(file: &DiffFile) -> Option<String> {
    if file.layer != Layer::Tests {
        return None;
    }
    for sym in &file.symbols {
        if sym.change == SymbolChangeKind::Deleted {
            let n = sym.name.as_str();
            if n.starts_with("test_") || n.starts_with("Test") || n.contains("test") {
                return Some(format!("deleted test '{}'", sym.name));
            }
        }
    }
    let removed_markers = file
        .hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .filter(|l| l.kind == DiffLineKind::Removed)
        .filter(|l| {
            let t = l.content.trim();
            t.contains("#[test]") || t.starts_with("it(") || t.starts_with("test(")
        })
        .count();
    let added_markers = file
        .hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .filter(|l| l.kind == DiffLineKind::Added)
        .filter(|l| {
            let t = l.content.trim();
            t.contains("#[test]") || t.starts_with("it(") || t.starts_with("test(")
        })
        .count();
    if removed_markers > added_markers {
        return Some(format!(
            "{} test case(s) removed",
            removed_markers - added_markers
        ));
    }
    None
}

pub fn evaluate_risks(files: &mut [DiffFile]) -> Vec<RiskFlag> {
    for file in files.iter_mut() {
        file.layer = classify_layer(&file.path);
        file.is_noise = is_noise_file(&file.path);
    }

    // Collect stems/paths of test files modified in this diff for UNTESTED_CHANGE check
    let test_file_paths: HashSet<String> = files
        .iter()
        .filter(|f| f.layer == Layer::Tests && !f.is_noise)
        .map(|f| f.path.clone())
        .collect();

    let mut tested_stems: HashSet<String> = HashSet::new();
    for tf_path in &test_file_paths {
        let lower = tf_path.to_ascii_lowercase();
        if let Some(stem) = Path::new(&lower).file_stem().and_then(|s| s.to_str()) {
            let cleaned = stem
                .trim_end_matches("_test")
                .trim_end_matches(".test")
                .trim_end_matches(".spec")
                .trim_start_matches("test_");
            if !cleaned.is_empty() {
                tested_stems.insert(cleaned.to_string());
            }
        }
    }

    let mut global_risks = Vec::new();

    for file in files.iter_mut() {
        file.risks.clear();
        if file.is_noise {
            continue;
        }

        // 1. PUBLIC_API_CHANGE
        for sym in &file.symbols {
            if sym.is_public
                && matches!(
                    sym.change,
                    SymbolChangeKind::SignatureChanged | SymbolChangeKind::Deleted
                )
            {
                let sev = if !file.callers.is_empty() {
                    RiskSeverity::High
                } else {
                    RiskSeverity::Medium
                };
                let flag = RiskFlag {
                    kind: RiskKind::PublicApiChange,
                    severity: sev,
                    file: file.path.clone(),
                    detail: format!("public {} '{}' {}", sym.kind, sym.name, sym.change),
                };
                file.risks.push(flag.clone());
                global_risks.push(flag);
                break; // One PUBLIC_API_CHANGE flag per file keeps output dense
            }
        }

        // 2. DELETED_TEST
        if let Some(detail) = has_deleted_test(file) {
            let flag = RiskFlag {
                kind: RiskKind::DeletedTest,
                severity: RiskSeverity::High,
                file: file.path.clone(),
                detail,
            };
            file.risks.push(flag.clone());
            global_risks.push(flag);
        }

        // 3. SECURITY_SENSITIVE
        if let Some(detail) = is_security_sensitive(file) {
            let flag = RiskFlag {
                kind: RiskKind::SecuritySensitive,
                severity: RiskSeverity::High,
                file: file.path.clone(),
                detail,
            };
            file.risks.push(flag.clone());
            global_risks.push(flag);
        }

        // 4. UNTESTED_CHANGE
        let churn = file.additions + file.deletions;
        if matches!(file.layer, Layer::Core | Layer::Api | Layer::Data)
            && (churn >= 15 || file.callers.len() >= 2)
        {
            let stem = Path::new(&file.path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let covered_in_diff = tested_stems.contains(&stem)
                || file.callers.iter().any(|c| {
                    classify_layer(&c.caller_file) == Layer::Tests
                        && test_file_paths.contains(&c.caller_file)
                });
            if !covered_in_diff {
                let flag = RiskFlag {
                    kind: RiskKind::UntestedChange,
                    severity: RiskSeverity::Medium,
                    file: file.path.clone(),
                    detail: format!(
                        "+{}/-{} lines with no test change in diff",
                        file.additions, file.deletions
                    ),
                };
                file.risks.push(flag.clone());
                global_risks.push(flag);
            }
        }

        // 5. HIGH_FAN_IN
        if file.callers.len() >= 3 {
            let flag = RiskFlag {
                kind: RiskKind::HighFanIn,
                severity: RiskSeverity::Medium,
                file: file.path.clone(),
                detail: format!("{} callers reference this file/symbols", file.callers.len()),
            };
            file.risks.push(flag.clone());
            global_risks.push(flag);
        }

        // 6. MASSIVE_CHURN
        if churn >= 300 {
            let flag = RiskFlag {
                kind: RiskKind::MassiveChurn,
                severity: RiskSeverity::Low,
                file: file.path.clone(),
                detail: format!("{churn} changed lines"),
            };
            file.risks.push(flag.clone());
            global_risks.push(flag);
        }

        file.risks.sort_by_key(|a| a.severity);
    }

    global_risks.sort_by(|a, b| a.severity.cmp(&b.severity).then(a.file.cmp(&b.file)));
    global_risks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{CallerRef, FileStatus, SymbolChange, SymbolKind};

    fn make_file(path: &str, add: usize, del: usize) -> DiffFile {
        DiffFile {
            path: path.to_string(),
            old_path: None,
            status: FileStatus::Modified,
            language: "rust".to_string(),
            layer: Layer::Other,
            is_noise: false,
            additions: add,
            deletions: del,
            hunks: Vec::new(),
            symbols: Vec::new(),
            callers: Vec::new(),
            risks: Vec::new(),
            raw_tokens: 0,
        }
    }

    #[test]
    fn classifies_layers_and_noise() {
        assert_eq!(classify_layer("src/api/routes.rs"), Layer::Api);
        assert_eq!(classify_layer("src/core/engine.rs"), Layer::Core);
        assert_eq!(classify_layer("db/migrations/001.sql"), Layer::Data);
        assert_eq!(classify_layer("web/components/Card.tsx"), Layer::Ui);
        assert_eq!(classify_layer("tests/auth_test.rs"), Layer::Tests);
        assert_eq!(classify_layer("Cargo.toml"), Layer::Config);
        assert_eq!(classify_layer("README.md"), Layer::Docs);

        assert!(is_noise_file("Cargo.lock"));
        assert!(is_noise_file("web/bundle.min.js"));
        assert!(is_noise_file("tests/snapshots/api.snap"));
        assert!(!is_noise_file("src/auth/token.rs"));
    }

    #[test]
    fn flags_all_risk_kinds() {
        let mut auth = make_file("src/auth/token.rs", 20, 5);
        auth.symbols.push(SymbolChange {
            name: "verify_jwt".to_string(),
            kind: SymbolKind::Function,
            change: SymbolChangeKind::SignatureChanged,
            is_public: true,
            old_sig: Some("pub fn verify_jwt(t: &str)".to_string()),
            new_sig: Some("pub fn verify_jwt(t: &str, leeway: u64)".to_string()),
            start_line: 1,
            end_line: 5,
        });
        for i in 0..3 {
            auth.callers.push(CallerRef {
                caller_file: format!("src/caller_{i}.rs"),
                line: 10,
                matched: "verify_jwt".to_string(),
            });
        }

        let mut billing = make_file("src/api/billing.rs", 320, 10);
        billing.additions = 320;

        let mut del_test = make_file("tests/billing_test.rs", 0, 10);
        del_test.symbols.push(SymbolChange {
            name: "test_invoice_refund".to_string(),
            kind: SymbolKind::Function,
            change: SymbolChangeKind::Deleted,
            is_public: false,
            old_sig: Some("fn test_invoice_refund()".to_string()),
            new_sig: None,
            start_line: 1,
            end_line: 10,
        });

        let lock = make_file("Cargo.lock", 500, 100);

        let mut files = vec![auth, billing, del_test, lock];
        let risks = evaluate_risks(&mut files);

        let kinds: HashSet<RiskKind> = risks.iter().map(|r| r.kind).collect();
        assert!(kinds.contains(&RiskKind::PublicApiChange));
        assert!(kinds.contains(&RiskKind::SecuritySensitive));
        assert!(kinds.contains(&RiskKind::HighFanIn));
        assert!(kinds.contains(&RiskKind::UntestedChange));
        assert!(kinds.contains(&RiskKind::MassiveChurn));
        assert!(kinds.contains(&RiskKind::DeletedTest));
        assert!(files[3].is_noise);
        assert!(files[3].risks.is_empty());
    }
}
