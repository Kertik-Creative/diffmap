use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

fn diffmap_bin() -> &'static str {
    env!("CARGO_BIN_EXE_diffmap")
}

fn make_temp_repo(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("{prefix}_{nanos}"));
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init"]);
    git(&dir, &["config", "user.email", "test@diffmap.dev"]);
    git(&dir, &["config", "user.name", "Diffmap Test"]);
    dir
}

fn git(dir: &std::path::Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .output()
        .expect("git failed");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
}

fn setup_realistic_repo() -> PathBuf {
    let dir = make_temp_repo("diffmap_e2e");
    fs::create_dir_all(dir.join("src/auth")).unwrap();
    fs::create_dir_all(dir.join("src/api")).unwrap();
    fs::create_dir_all(dir.join("web")).unwrap();
    fs::create_dir_all(dir.join("scripts")).unwrap();
    fs::create_dir_all(dir.join("tests")).unwrap();

    fs::write(
        dir.join("src/auth/token.rs"),
        "pub fn verify_jwt(token: &str) -> bool {\n    !token.is_empty()\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/api/middleware.rs"),
        "use crate::auth::token::verify_jwt;\npub fn guard(t: &str) -> bool {\n    verify_jwt(t)\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("src/api/billing.rs"),
        "pub fn create_invoice(amount: u64) -> u64 {\n    amount\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("web/client.ts"),
        "export function fetchInvoice(id: string) {\n  return id;\n}\n",
    )
    .unwrap();
    fs::write(
        dir.join("scripts/sync.py"),
        "def sync_all():\n    return True\n",
    )
    .unwrap();
    fs::write(
        dir.join("tests/auth_test.rs"),
        "#[test]\nfn test_jwt_valid() {\n    assert!(true);\n}\n\n#[test]\nfn test_jwt_expired() {\n    assert!(true);\n}\n",
    )
    .unwrap();

    let mut lock = String::new();
    for i in 0..400 {
        lock.push_str(&format!(
            "[[package]]\nname = \"dep-{i}\"\nversion = \"1.0.0\"\n"
        ));
    }
    fs::write(dir.join("Cargo.lock"), lock).unwrap();

    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-m", "initial commit"]);

    // Commit 2: signature change, security file, untested billing churn, deleted test, lock churn, XSS payload
    fs::write(
        dir.join("src/auth/token.rs"),
        "pub fn verify_jwt(token: &str, leeway: u64) -> bool {\n    !token.is_empty() && leeway <= 60\n}\n",
    )
    .unwrap();

    let mut billing = String::from("pub fn create_invoice(amount: u64) -> u64 {\n");
    for i in 0..20 {
        billing.push_str(&format!("    let _step_{i} = amount + {i};\n"));
    }
    billing.push_str("    amount\n}\n");
    fs::write(dir.join("src/api/billing.rs"), billing).unwrap();

    fs::write(
        dir.join("web/client.ts"),
        "export function fetchInvoice(id: string) {\n  const x = \"</script><img src=x onerror=alert(1)>\";\n  return id + x;\n}\n",
    )
    .unwrap();

    fs::write(
        dir.join("scripts/sync.py"),
        "def sync_all(force=False):\n    return force or True\n",
    )
    .unwrap();

    fs::write(
        dir.join("tests/auth_test.rs"),
        "#[test]\nfn test_jwt_valid() {\n    assert!(true);\n}\n",
    )
    .unwrap();

    let mut lock2 = String::new();
    for i in 0..400 {
        lock2.push_str(&format!(
            "[[package]]\nname = \"dep-{i}\"\nversion = \"1.1.0\"\n"
        ));
    }
    fs::write(dir.join("Cargo.lock"), lock2).unwrap();

    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-m", "feat: auth leeway and billing"]);

    dir
}

#[test]
fn end_to_end_cli_html_and_mcp() {
    let dir = setup_realistic_repo();

    // 1. Compact mode
    let out = Command::new(diffmap_bin())
        .current_dir(&dir)
        .args(["HEAD~1..HEAD", "--compact"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let compact = String::from_utf8(out.stdout).unwrap();
    assert!(compact.contains("PUBLIC_API_CHANGE"), "got:\n{compact}");
    assert!(compact.contains("SECURITY_SENSITIVE"), "got:\n{compact}");
    assert!(compact.contains("DELETED_TEST"), "got:\n{compact}");
    assert!(compact.contains("UNTESTED_CHANGE"), "got:\n{compact}");
    assert!(
        compact.contains("[NOISE] 1 collapsed: Cargo.lock"),
        "got:\n{compact}"
    );
    assert!(compact.contains("middleware.rs"), "got:\n{compact}");
    assert!(compact.contains("saved)"), "got:\n{compact}");

    // Parse savings pct from header: "(XX% saved)"
    let pct_str = compact
        .lines()
        .next()
        .unwrap()
        .rsplit('(')
        .next()
        .unwrap()
        .split('%')
        .next()
        .unwrap();
    let pct: f64 = pct_str.parse().unwrap();
    assert!(
        pct >= 70.0,
        "expected >= 70% token savings, got {pct}%:\n{compact}"
    );

    // 2. Tight budget
    let out = Command::new(diffmap_bin())
        .current_dir(&dir)
        .args(["HEAD~1..HEAD", "--budget", "200"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let tight = String::from_utf8(out.stdout).unwrap();
    assert!(tight.contains("SECURITY_SENSITIVE"));
    assert!(tight.contains("PUBLIC_API_CHANGE"));
    assert!(tight.contains("omitted to fit budget"), "got:\n{tight}");

    // 3. Hunk drill-down
    let out = Command::new(diffmap_bin())
        .current_dir(&dir)
        .args(["hunk", "H1", "HEAD~1..HEAD"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let hunk = String::from_utf8(out.stdout).unwrap();
    assert!(hunk.contains("H1 —"));
    assert!(hunk.contains("@@"));

    // 4. Callers query
    let out = Command::new(diffmap_bin())
        .current_dir(&dir)
        .args(["callers", "verify_jwt", "HEAD~1..HEAD"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let callers = String::from_utf8(out.stdout).unwrap();
    assert!(callers.contains("src/api/middleware.rs"), "got:\n{callers}");

    // 5. HTML report + XSS escaping + zero CDN
    let report_path = dir.join("review.html");
    let out = Command::new(diffmap_bin())
        .current_dir(&dir)
        .args(["HEAD~1..HEAD", "--html", report_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let html = fs::read_to_string(&report_path).unwrap();
    assert!(html.contains("<!DOCTYPE html>"));
    assert!(!html.contains("</script><img"));
    assert!(html.contains("<\\/script><img"));
    assert!(!html.contains("https://cdn"));

    // 6. MCP stdio roundtrip
    let mut child = Command::new(diffmap_bin())
        .args(["mcp", "--repo", dir.to_str().unwrap()])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();

    {
        let stdin = child.stdin.as_mut().unwrap();
        let reqs = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"diff_map","arguments":{"range":"HEAD~1..HEAD"}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"diff_hunk","arguments":{"id":"H1","range":"HEAD~1..HEAD"}}}"#,
        ];
        for r in reqs {
            writeln!(stdin, "{r}").unwrap();
        }
    }
    let mcp_out = child.wait_with_output().unwrap();
    assert!(mcp_out.status.success());
    let responses: Vec<Value> = String::from_utf8(mcp_out.stdout)
        .unwrap()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(responses.len(), 4);
    assert_eq!(responses[1]["result"]["tools"].as_array().unwrap().len(), 3);
    assert!(responses[2]["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("DIFFMAP"));
    assert!(responses[3]["result"]["content"][0]["text"]
        .as_str()
        .unwrap()
        .contains("H1 —"));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn empty_diff_exits_zero_with_message() {
    let dir = make_temp_repo("diffmap_empty");
    fs::write(dir.join("README.md"), "# empty\n").unwrap();
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "-m", "init"]);

    let out = Command::new(diffmap_bin())
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(String::from_utf8(out.stdout)
        .unwrap()
        .contains("No changes found."));

    let _ = fs::remove_dir_all(&dir);
}
