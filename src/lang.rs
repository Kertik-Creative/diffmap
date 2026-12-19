use crate::model::{DiffFile, DiffLineKind, SymbolChange, SymbolChangeKind, SymbolKind};
use std::collections::HashMap;
use std::path::Path;
use tree_sitter::{Node, Parser};

#[derive(Debug, Clone)]
pub struct ExtractedSymbol {
    pub name: String,
    pub kind: SymbolKind,
    pub is_public: bool,
    pub signature: String,
    pub start_line: usize,
    pub end_line: usize,
}

pub fn detect_language(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "rs" => "rust",
        "ts" | "mts" | "cts" => "typescript",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" | "jsx" => "javascript",
        "py" | "pyi" => "python",
        "go" => "go",
        "json" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "md" | "markdown" => "markdown",
        "sql" => "sql",
        "html" | "htm" => "html",
        "css" | "scss" => "css",
        "sh" | "bash" | "zsh" => "shell",
        _ => "other",
    }
}

fn clean_signature(raw: &str) -> String {
    let first = raw
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .trim_end_matches('{')
        .trim_end_matches(':')
        .trim();
    if first.chars().count() > 120 {
        let mut s: String = first.chars().take(117).collect();
        s.push_str("...");
        s
    } else {
        first.to_string()
    }
}

fn node_text<'a>(node: Node, source: &'a str) -> &'a str {
    let range = node.byte_range();
    source.get(range).unwrap_or("")
}

fn child_text(node: Node, field: &str, source: &str) -> Option<String> {
    node.child_by_field_name(field)
        .map(|n| node_text(n, source).trim().to_string())
        .filter(|s| !s.is_empty())
}

fn rust_is_public(node: Node, source: &str) -> bool {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "visibility_modifier" {
            return node_text(child, source).starts_with("pub");
        }
    }
    false
}

fn collect_rust(node: Node, source: &str, out: &mut Vec<ExtractedSymbol>) {
    let kind = match node.kind() {
        "function_item" => Some(SymbolKind::Function),
        "struct_item" => Some(SymbolKind::Struct),
        "enum_item" => Some(SymbolKind::Enum),
        "trait_item" => Some(SymbolKind::Trait),
        "type_item" => Some(SymbolKind::TypeAlias),
        "const_item" => Some(SymbolKind::Const),
        "impl_item" => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "declaration_list" {
                    let mut c2 = child.walk();
                    for item in child.children(&mut c2) {
                        if item.kind() == "function_item" {
                            if let Some(name) = child_text(item, "name", source) {
                                out.push(ExtractedSymbol {
                                    name,
                                    kind: SymbolKind::Method,
                                    is_public: rust_is_public(item, source),
                                    signature: clean_signature(node_text(item, source)),
                                    start_line: item.start_position().row + 1,
                                    end_line: item.end_position().row + 1,
                                });
                            }
                        }
                    }
                }
            }
            return;
        }
        _ => None,
    };

    if let Some(sym_kind) = kind {
        if let Some(name) = child_text(node, "name", source) {
            out.push(ExtractedSymbol {
                name,
                kind: sym_kind,
                is_public: rust_is_public(node, source),
                signature: clean_signature(node_text(node, source)),
                start_line: node.start_position().row + 1,
                end_line: node.end_position().row + 1,
            });
        }
        return;
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_rust(child, source, out);
    }
}

fn collect_ts_js(node: Node, source: &str, exported: bool, out: &mut Vec<ExtractedSymbol>) {
    if node.kind() == "export_statement" {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            collect_ts_js(child, source, true, out);
        }
        return;
    }

    let sym_kind = match node.kind() {
        "function_declaration" => Some(SymbolKind::Function),
        "method_definition" => Some(SymbolKind::Method),
        "class_declaration" => Some(SymbolKind::Class),
        "interface_declaration" => Some(SymbolKind::Interface),
        "type_alias_declaration" => Some(SymbolKind::TypeAlias),
        "enum_declaration" => Some(SymbolKind::Enum),
        _ => None,
    };

    if let Some(kind) = sym_kind {
        if let Some(name) = child_text(node, "name", source) {
            out.push(ExtractedSymbol {
                name,
                kind,
                is_public: exported,
                signature: clean_signature(node_text(node, source)),
                start_line: node.start_position().row + 1,
                end_line: node.end_position().row + 1,
            });
        }
        if node.kind() == "class_declaration" {
            if let Some(body) = node.child_by_field_name("body") {
                let mut cursor = body.walk();
                for child in body.children(&mut cursor) {
                    if child.kind() == "method_definition" {
                        collect_ts_js(child, source, exported, out);
                    }
                }
            }
        }
        return;
    }

    if node.kind() == "lexical_declaration" {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == "variable_declarator" {
                let is_fn = child
                    .child_by_field_name("value")
                    .map(|v| {
                        matches!(
                            v.kind(),
                            "arrow_function" | "function_expression" | "function"
                        )
                    })
                    .unwrap_or(false);
                if is_fn {
                    if let Some(name) = child_text(child, "name", source) {
                        out.push(ExtractedSymbol {
                            name,
                            kind: SymbolKind::Function,
                            is_public: exported,
                            signature: clean_signature(node_text(node, source)),
                            start_line: node.start_position().row + 1,
                            end_line: node.end_position().row + 1,
                        });
                    }
                }
            }
        }
        return;
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_ts_js(child, source, exported, out);
    }
}

fn collect_python(node: Node, source: &str, in_class: bool, out: &mut Vec<ExtractedSymbol>) {
    match node.kind() {
        "function_definition" => {
            if let Some(name) = child_text(node, "name", source) {
                let is_public = !name.starts_with('_');
                out.push(ExtractedSymbol {
                    name,
                    kind: if in_class {
                        SymbolKind::Method
                    } else {
                        SymbolKind::Function
                    },
                    is_public,
                    signature: clean_signature(node_text(node, source)),
                    start_line: node.start_position().row + 1,
                    end_line: node.end_position().row + 1,
                });
            }
        }
        "class_definition" => {
            if let Some(name) = child_text(node, "name", source) {
                let is_public = !name.starts_with('_');
                out.push(ExtractedSymbol {
                    name,
                    kind: SymbolKind::Class,
                    is_public,
                    signature: clean_signature(node_text(node, source)),
                    start_line: node.start_position().row + 1,
                    end_line: node.end_position().row + 1,
                });
                if let Some(body) = node.child_by_field_name("body") {
                    let mut cursor = body.walk();
                    for child in body.children(&mut cursor) {
                        collect_python(child, source, true, out);
                    }
                }
            }
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                collect_python(child, source, in_class, out);
            }
        }
    }
}

fn go_is_public(name: &str) -> bool {
    name.chars()
        .next()
        .map(|c| c.is_ascii_uppercase())
        .unwrap_or(false)
}

fn collect_go(node: Node, source: &str, out: &mut Vec<ExtractedSymbol>) {
    match node.kind() {
        "function_declaration" => {
            if let Some(name) = child_text(node, "name", source) {
                out.push(ExtractedSymbol {
                    is_public: go_is_public(&name),
                    name,
                    kind: SymbolKind::Function,
                    signature: clean_signature(node_text(node, source)),
                    start_line: node.start_position().row + 1,
                    end_line: node.end_position().row + 1,
                });
            }
        }
        "method_declaration" => {
            if let Some(name) = child_text(node, "name", source) {
                out.push(ExtractedSymbol {
                    is_public: go_is_public(&name),
                    name,
                    kind: SymbolKind::Method,
                    signature: clean_signature(node_text(node, source)),
                    start_line: node.start_position().row + 1,
                    end_line: node.end_position().row + 1,
                });
            }
        }
        "type_declaration" => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == "type_spec" {
                    if let Some(name) = child_text(child, "name", source) {
                        let kind = match child.child_by_field_name("type").map(|t| t.kind()) {
                            Some("struct_type") => SymbolKind::Struct,
                            Some("interface_type") => SymbolKind::Interface,
                            _ => SymbolKind::TypeAlias,
                        };
                        out.push(ExtractedSymbol {
                            is_public: go_is_public(&name),
                            name,
                            kind,
                            signature: clean_signature(node_text(child, source)),
                            start_line: child.start_position().row + 1,
                            end_line: child.end_position().row + 1,
                        });
                    }
                }
            }
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                collect_go(child, source, out);
            }
        }
    }
}

fn extract_generic_fallback(source: &str) -> Vec<ExtractedSymbol> {
    let mut out = Vec::new();
    let prefixes = [
        ("fn ", SymbolKind::Function),
        ("func ", SymbolKind::Function),
        ("def ", SymbolKind::Function),
        ("class ", SymbolKind::Class),
        ("interface ", SymbolKind::Interface),
        ("struct ", SymbolKind::Struct),
    ];
    for (idx, line) in source.lines().enumerate() {
        let trimmed = line.trim();
        let (is_pub, rest) = if let Some(r) = trimmed.strip_prefix("pub ") {
            (true, r.trim())
        } else if let Some(r) = trimmed.strip_prefix("export ") {
            (true, r.trim())
        } else {
            (false, trimmed)
        };
        for (prefix, kind) in prefixes {
            if let Some(after) = rest.strip_prefix(prefix) {
                let name: String = after
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    out.push(ExtractedSymbol {
                        name,
                        kind,
                        is_public: is_pub,
                        signature: clean_signature(trimmed),
                        start_line: idx + 1,
                        end_line: idx + 1,
                    });
                }
                break;
            }
        }
    }
    out
}

pub fn extract_symbols(lang: &str, source: &str) -> Vec<ExtractedSymbol> {
    if source.is_empty() {
        return Vec::new();
    }
    let mut parser = Parser::new();
    let ts_lang = match lang {
        "rust" => Some(tree_sitter_rust::LANGUAGE.into()),
        "typescript" => Some(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into()),
        "tsx" => Some(tree_sitter_typescript::LANGUAGE_TSX.into()),
        "javascript" => Some(tree_sitter_javascript::LANGUAGE.into()),
        "python" => Some(tree_sitter_python::LANGUAGE.into()),
        "go" => Some(tree_sitter_go::LANGUAGE.into()),
        _ => None,
    };

    let Some(language) = ts_lang else {
        return extract_generic_fallback(source);
    };

    if parser.set_language(&language).is_err() {
        return extract_generic_fallback(source);
    }

    let Some(tree) = parser.parse(source, None) else {
        return extract_generic_fallback(source);
    };

    let root = tree.root_node();
    let mut out = Vec::new();
    match lang {
        "rust" => collect_rust(root, source, &mut out),
        "typescript" | "tsx" | "javascript" => collect_ts_js(root, source, false, &mut out),
        "python" => collect_python(root, source, false, &mut out),
        "go" => collect_go(root, source, &mut out),
        _ => {}
    }
    out
}

fn spans_overlap(a_start: usize, a_end: usize, b_start: usize, b_end: usize) -> bool {
    a_start <= b_end && b_start <= a_end
}

pub fn analyze_file_symbols(file: &mut DiffFile, old_src: Option<&str>, new_src: Option<&str>) {
    let lang = detect_language(&file.path);
    file.language = lang.to_string();

    let old_syms = old_src
        .map(|s| extract_symbols(lang, s))
        .unwrap_or_default();
    let new_syms = new_src
        .map(|s| extract_symbols(lang, s))
        .unwrap_or_default();

    let old_by_key: HashMap<(&str, &str), &ExtractedSymbol> = old_syms
        .iter()
        .map(|s| ((s.name.as_str(), kind_key(s.kind)), s))
        .collect();
    let new_by_key: HashMap<(&str, &str), &ExtractedSymbol> = new_syms
        .iter()
        .map(|s| ((s.name.as_str(), kind_key(s.kind)), s))
        .collect();

    let mut file_sym_map: HashMap<(String, String), SymbolChange> = HashMap::new();

    for hunk in &mut file.hunks {
        let mut hunk_syms: HashMap<(String, String), SymbolChange> = HashMap::new();

        let new_changed: Vec<usize> = hunk
            .lines
            .iter()
            .filter(|l| l.kind == DiffLineKind::Added)
            .filter_map(|l| l.new_line)
            .collect();
        let old_changed: Vec<usize> = hunk
            .lines
            .iter()
            .filter(|l| l.kind == DiffLineKind::Removed)
            .filter_map(|l| l.old_line)
            .collect();

        let new_range = min_max(&new_changed).unwrap_or((
            hunk.new_start,
            hunk.new_start + hunk.new_count.saturating_sub(1),
        ));
        let old_range = min_max(&old_changed).unwrap_or((
            hunk.old_start,
            hunk.old_start + hunk.old_count.saturating_sub(1),
        ));

        // Inspect symbols in the new version touched by added/modified lines
        for nsym in &new_syms {
            let touches_new = !new_changed.is_empty()
                && spans_overlap(nsym.start_line, nsym.end_line, new_range.0, new_range.1);
            let touches_old_line_inside = !old_changed.is_empty()
                && old_by_key
                    .get(&(nsym.name.as_str(), kind_key(nsym.kind)))
                    .map(|os| spans_overlap(os.start_line, os.end_line, old_range.0, old_range.1))
                    .unwrap_or(false);
            if !touches_new && !touches_old_line_inside {
                continue;
            }
            let key = (nsym.name.clone(), kind_key(nsym.kind).to_string());
            let sc = if let Some(osym) = old_by_key.get(&(nsym.name.as_str(), kind_key(nsym.kind)))
            {
                let change = if osym.signature != nsym.signature {
                    SymbolChangeKind::SignatureChanged
                } else {
                    SymbolChangeKind::Modified
                };
                SymbolChange {
                    name: nsym.name.clone(),
                    kind: nsym.kind,
                    change,
                    is_public: nsym.is_public || osym.is_public,
                    old_sig: Some(osym.signature.clone()),
                    new_sig: Some(nsym.signature.clone()),
                    start_line: nsym.start_line,
                    end_line: nsym.end_line,
                }
            } else {
                SymbolChange {
                    name: nsym.name.clone(),
                    kind: nsym.kind,
                    change: SymbolChangeKind::Added,
                    is_public: nsym.is_public,
                    old_sig: None,
                    new_sig: Some(nsym.signature.clone()),
                    start_line: nsym.start_line,
                    end_line: nsym.end_line,
                }
            };
            file_sym_map
                .entry(key.clone())
                .or_insert_with(|| sc.clone());
            hunk_syms.entry(key).or_insert(sc);
        }

        // Inspect symbols deleted from the old version
        for osym in &old_syms {
            if new_by_key.contains_key(&(osym.name.as_str(), kind_key(osym.kind))) {
                continue;
            }
            let touches = !old_changed.is_empty()
                && spans_overlap(osym.start_line, osym.end_line, old_range.0, old_range.1);
            if !touches {
                continue;
            }
            let key = (osym.name.clone(), kind_key(osym.kind).to_string());
            let sc = SymbolChange {
                name: osym.name.clone(),
                kind: osym.kind,
                change: SymbolChangeKind::Deleted,
                is_public: osym.is_public,
                old_sig: Some(osym.signature.clone()),
                new_sig: None,
                start_line: osym.start_line,
                end_line: osym.end_line,
            };
            file_sym_map
                .entry(key.clone())
                .or_insert_with(|| sc.clone());
            hunk_syms.entry(key).or_insert(sc);
        }

        let mut hlist: Vec<SymbolChange> = hunk_syms.into_values().collect();
        hlist.sort_by_key(|s| (s.start_line, s.name.clone()));
        hunk.symbols = hlist;
    }

    let mut flist: Vec<SymbolChange> = file_sym_map.into_values().collect();
    flist.sort_by_key(|s| (s.start_line, s.name.clone()));
    file.symbols = flist;
}

fn kind_key(k: SymbolKind) -> &'static str {
    match k {
        SymbolKind::Function => "fn",
        SymbolKind::Method => "method",
        SymbolKind::Struct => "struct",
        SymbolKind::Class => "class",
        SymbolKind::Interface => "interface",
        SymbolKind::Trait => "trait",
        SymbolKind::Enum => "enum",
        SymbolKind::TypeAlias => "type",
        SymbolKind::Const => "const",
        SymbolKind::Other => "other",
    }
}

fn min_max(lines: &[usize]) -> Option<(usize, usize)> {
    let min = *lines.iter().min()?;
    let max = *lines.iter().max()?;
    Some((min, max))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::parse_unified_diff;

    #[test]
    fn extracts_rust_symbols_and_detects_sig_change() {
        let old =
            "pub fn verify_jwt(token: &str) -> bool {\n    !token.is_empty()\n}\nfn helper() {}\n";
        let new = "pub fn verify_jwt(token: &str, leeway: u64) -> bool {\n    !token.is_empty() && leeway < 60\n}\nfn helper() {}\n";
        let diff = r#"diff --git a/src/auth.rs b/src/auth.rs
--- a/src/auth.rs
+++ b/src/auth.rs
@@ -1,3 +1,3 @@
-pub fn verify_jwt(token: &str) -> bool {
-    !token.is_empty()
+pub fn verify_jwt(token: &str, leeway: u64) -> bool {
+    !token.is_empty() && leeway < 60
 }
"#;
        let mut files = parse_unified_diff(diff);
        analyze_file_symbols(&mut files[0], Some(old), Some(new));
        assert_eq!(files[0].language, "rust");
        assert_eq!(files[0].symbols.len(), 1);
        let s = &files[0].symbols[0];
        assert_eq!(s.name, "verify_jwt");
        assert!(s.is_public);
        assert_eq!(s.change, SymbolChangeKind::SignatureChanged);
    }

    #[test]
    fn extracts_typescript_python_and_go_symbols() {
        let ts = "export interface User { id: string }\nexport function getUser(id: string) { return id }\nfunction local() {}\n";
        let ts_syms = extract_symbols("typescript", ts);
        assert!(ts_syms
            .iter()
            .any(|s| s.name == "User" && s.is_public && s.kind == SymbolKind::Interface));
        assert!(ts_syms
            .iter()
            .any(|s| s.name == "getUser" && s.is_public && s.kind == SymbolKind::Function));
        assert!(ts_syms.iter().any(|s| s.name == "local" && !s.is_public));

        let py = "class Billing:\n    def charge(self, amount):\n        return amount\ndef _internal():\n    pass\n";
        let py_syms = extract_symbols("python", py);
        assert!(py_syms
            .iter()
            .any(|s| s.name == "Billing" && s.is_public && s.kind == SymbolKind::Class));
        assert!(py_syms
            .iter()
            .any(|s| s.name == "charge" && s.is_public && s.kind == SymbolKind::Method));
        assert!(py_syms
            .iter()
            .any(|s| s.name == "_internal" && !s.is_public));

        let go =
            "package api\nfunc HandleReq() {}\nfunc helper() {}\ntype Config struct { Port int }\n";
        let go_syms = extract_symbols("go", go);
        assert!(go_syms.iter().any(|s| s.name == "HandleReq" && s.is_public));
        assert!(go_syms.iter().any(|s| s.name == "helper" && !s.is_public));
        assert!(go_syms
            .iter()
            .any(|s| s.name == "Config" && s.is_public && s.kind == SymbolKind::Struct));
    }

    #[test]
    fn handles_new_and_deleted_files_without_panicking() {
        let new_diff = r#"diff --git a/src/added.rs b/src/added.rs
new file mode 100644
--- /dev/null
+++ b/src/added.rs
@@ -0,0 +1,2 @@
+pub fn created() {}
+fn priv_fn() {}
"#;
        let mut nf = parse_unified_diff(new_diff);
        analyze_file_symbols(
            &mut nf[0],
            None,
            Some("pub fn created() {}\nfn priv_fn() {}\n"),
        );
        assert!(nf[0]
            .symbols
            .iter()
            .any(|s| s.name == "created" && s.change == SymbolChangeKind::Added));

        let del_diff = r#"diff --git a/src/gone.rs b/src/gone.rs
deleted file mode 100644
--- a/src/gone.rs
+++ /dev/null
@@ -1,2 +0,0 @@
-pub fn removed() {}
-fn gone() {}
"#;
        let mut df = parse_unified_diff(del_diff);
        analyze_file_symbols(
            &mut df[0],
            Some("pub fn removed() {}\nfn gone() {}\n"),
            None,
        );
        assert!(df[0]
            .symbols
            .iter()
            .any(|s| s.name == "removed" && s.change == SymbolChangeKind::Deleted));
    }
}
