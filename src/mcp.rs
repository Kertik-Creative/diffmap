use crate::model::DiffSource;
use crate::render_compact::{render_callers, render_hunk};
use crate::{analyze, AnalyzeOptions};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

fn tools_schema() -> Value {
    json!([
        {
            "name": "diff_map",
            "description": "Compact diff map",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "range": { "type": "string" },
                    "budget": { "type": "integer" }
                }
            }
        },
        {
            "name": "diff_hunk",
            "description": "Raw hunk by ID",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "range": { "type": "string" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "diff_callers",
            "description": "Callers of symbol/file",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "range": { "type": "string" }
                },
                "required": ["query"]
            }
        }
    ])
}

fn source_from_args(args: &Value) -> DiffSource {
    if args.get("staged").and_then(Value::as_bool).unwrap_or(false) {
        DiffSource::Staged
    } else if let Some(r) = args
        .get("range")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        DiffSource::Range(r.to_string())
    } else {
        DiffSource::WorkingTree
    }
}

fn jsonrpc_ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn jsonrpc_err(id: Value, code: i64, message: impl Into<String>) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message.into() }
    })
}

fn handle_request(req: &Value, default_repo: &Option<PathBuf>) -> Option<Value> {
    let id = req.get("id").cloned();
    let method = req.get("method").and_then(Value::as_str).unwrap_or("");

    // Notifications (no id) must never produce a response.
    let id = id?;

    match method {
        "initialize" => Some(jsonrpc_ok(
            id,
            json!({
                "protocolVersion": "2024-11-05",
                "capabilities": { "tools": {} },
                "serverInfo": {
                    "name": "diffmap",
                    "version": env!("CARGO_PKG_VERSION")
                }
            }),
        )),
        "ping" => Some(jsonrpc_ok(id, json!({}))),
        "tools/list" => Some(jsonrpc_ok(id, json!({ "tools": tools_schema() }))),
        "tools/call" => {
            let params = req.get("params").unwrap_or(&Value::Null);
            let name = params.get("name").and_then(Value::as_str).unwrap_or("");
            let args = params.get("arguments").unwrap_or(&Value::Null);
            let source = source_from_args(args);
            let budget = args
                .get("budget")
                .and_then(Value::as_u64)
                .map(|b| b as usize)
                .unwrap_or(1200);

            let opts = AnalyzeOptions {
                repo: default_repo.clone(),
                source,
                budget,
                no_graph: false,
            };

            match name {
                "diff_map" => match analyze(&opts) {
                    Ok((_, compact)) => Some(jsonrpc_ok(
                        id,
                        json!({ "content": [{ "type": "text", "text": compact }] }),
                    )),
                    Err(e) => Some(jsonrpc_ok(
                        id,
                        json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
                    )),
                },
                "diff_hunk" => {
                    let Some(hunk_id) = args.get("id").and_then(Value::as_str) else {
                        return Some(jsonrpc_err(id, -32602, "missing required argument: id"));
                    };
                    match analyze(&opts).and_then(|(a, _)| render_hunk(&a, hunk_id)) {
                        Ok(text) => Some(jsonrpc_ok(
                            id,
                            json!({ "content": [{ "type": "text", "text": text }] }),
                        )),
                        Err(e) => Some(jsonrpc_ok(
                            id,
                            json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
                        )),
                    }
                }
                "diff_callers" => {
                    let Some(query) = args.get("query").and_then(Value::as_str) else {
                        return Some(jsonrpc_err(id, -32602, "missing required argument: query"));
                    };
                    match analyze(&opts) {
                        Ok((a, _)) => Some(jsonrpc_ok(
                            id,
                            json!({ "content": [{ "type": "text", "text": render_callers(&a, query) }] }),
                        )),
                        Err(e) => Some(jsonrpc_ok(
                            id,
                            json!({ "content": [{ "type": "text", "text": e }], "isError": true }),
                        )),
                    }
                }
                _ => Some(jsonrpc_err(id, -32601, format!("unknown tool: {name}"))),
            }
        }
        _ => Some(jsonrpc_err(
            id,
            -32601,
            format!("method not found: {method}"),
        )),
    }
}

pub fn run_mcp_io<R: BufRead, W: Write>(
    reader: R,
    mut writer: W,
    default_repo: Option<PathBuf>,
) -> io::Result<()> {
    for line in reader.lines() {
        let line = line?;
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(req) = serde_json::from_str::<Value>(trimmed) else {
            let err = jsonrpc_err(Value::Null, -32700, "parse error");
            writeln!(writer, "{}", serde_json::to_string(&err).unwrap())?;
            writer.flush()?;
            continue;
        };
        if let Some(resp) = handle_request(&req, &default_repo) {
            writeln!(writer, "{}", serde_json::to_string(&resp).unwrap())?;
            writer.flush()?;
        }
    }
    Ok(())
}

pub fn run_mcp_stdio(default_repo: Option<PathBuf>) -> io::Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    run_mcp_io(stdin.lock(), stdout.lock(), default_repo)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::budget::estimate_tokens;

    #[test]
    fn mcp_tools_schema_is_under_300_tokens() {
        let raw = serde_json::to_string(&tools_schema()).unwrap();
        let tok = estimate_tokens(&raw);
        assert!(tok < 300, "MCP schema too bloated: {tok} tokens");
    }

    #[test]
    fn mcp_handles_init_notification_list_and_errors() {
        let input = [
            r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#,
            r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"nope","arguments":{}}}"#,
            r#"{"jsonrpc":"2.0","id":4,"method":"unknown/method"}"#,
        ]
        .join("\n")
            + "\n";

        let mut output = Vec::new();
        run_mcp_io(input.as_bytes(), &mut output, None).unwrap();
        let lines: Vec<Value> = String::from_utf8(output)
            .unwrap()
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();

        // Notification must NOT produce a response -> 4 responses for 5 messages.
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0]["id"], 1);
        assert_eq!(lines[0]["result"]["serverInfo"]["name"], "diffmap");
        assert_eq!(lines[1]["id"], 2);
        assert_eq!(lines[1]["result"]["tools"].as_array().unwrap().len(), 3);
        assert_eq!(lines[2]["id"], 3);
        assert_eq!(lines[2]["error"]["code"], -32601);
        assert_eq!(lines[3]["id"], 4);
        assert_eq!(lines[3]["error"]["code"], -32601);
    }
}
