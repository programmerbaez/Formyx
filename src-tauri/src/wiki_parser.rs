use tree_sitter::{Language, Parser};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiSymbol {
    pub name: String,
    pub kind: String,
    pub line: usize,
    pub signature: String,
    pub documentation: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WikiParseResult {
    pub language: String,
    pub symbols: Vec<WikiSymbol>,
    pub limitation: Option<String>,
}

fn grammar(path: &str) -> Option<(&'static str, Language)> {
    let ext = path.rsplit('.').next()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "rs" => ("Rust", tree_sitter_rust::LANGUAGE.into()),
        "js" | "jsx" | "mjs" | "cjs" => ("JavaScript", tree_sitter_javascript::LANGUAGE.into()),
        "ts" => (
            "TypeScript",
            tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        ),
        "tsx" => ("TSX", tree_sitter_typescript::LANGUAGE_TSX.into()),
        "php" => ("PHP", tree_sitter_php::LANGUAGE_PHP.into()),
        "py" => ("Python", tree_sitter_python::LANGUAGE.into()),
        "swift" => ("Swift", tree_sitter_swift::LANGUAGE.into()),
        "sql" => ("SQL", tree_sitter_sequel::LANGUAGE.into()),
        _ => return None,
    })
}

pub fn analyze(relative_path: &str, source_text: &str) -> WikiParseResult {
    let Some((language, grammar)) = grammar(relative_path) else {
        return WikiParseResult {
            language: "Unknown".into(),
            symbols: Vec::new(),
            limitation: Some("Unsupported language; structural analysis unavailable".into()),
        };
    };
    let mut parser = Parser::new();
    if parser.set_language(&grammar).is_err() {
        return WikiParseResult {
            language: language.into(),
            symbols: Vec::new(),
            limitation: Some("Grammar ABI incompatible; structural analysis unavailable".into()),
        };
    }
    let Some(tree) = parser.parse(source_text, None) else {
        return WikiParseResult {
            language: language.into(),
            symbols: Vec::new(),
            limitation: Some("Parser did not produce a syntax tree".into()),
        };
    };
    let mut symbols = Vec::new();
    let mut stack = vec![tree.root_node()];
    while let Some(node) = stack.pop() {
        let kind = node.kind();
        if matches!(
            kind,
            "function_item"
                | "function_declaration"
                | "function_definition"
                | "method_declaration"
                | "method_definition"
                | "class_declaration"
                | "class_definition"
                | "struct_item"
                | "struct_declaration"
                | "enum_item"
                | "enum_declaration"
                | "interface_declaration"
                | "trait_item"
                | "impl_item"
                | "type_alias_declaration"
                | "import_declaration"
                | "export_statement"
                | "use_declaration"
                | "namespace_definition"
                | "function_signature_item"
                | "protocol_declaration"
                | "create_query"
                | "create_function"
                | "create_table"
        ) {
            let name_node = node.child_by_field_name("name").or_else(|| {
                (kind == "create_table")
                    .then(|| {
                        (0..node.child_count())
                            .filter_map(|i| node.child(i))
                            .find(|child| child.kind() == "object_reference")
                    })
                    .flatten()
                    .and_then(|reference| reference.child_by_field_name("name"))
            });
            if let Some(name_node) = name_node {
                if let Ok(name) = name_node.utf8_text(source_text.as_bytes()) {
                    let signature_end = node
                        .child_by_field_name("body")
                        .map_or(node.end_byte(), |body| body.start_byte());
                    let signature = source_text
                        .get(node.start_byte()..signature_end)
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let mut docs = Vec::new();
                    for line in source_text[..node.start_byte()].lines().rev() {
                        let line = line.trim();
                        if line.starts_with("///")
                            || line.starts_with("//!")
                            || line.starts_with("/**")
                            || line.starts_with("*")
                        {
                            docs.push(line);
                        } else if !line.is_empty() {
                            break;
                        }
                    }
                    docs.reverse();
                    let documentation = (!docs.is_empty()).then(|| docs.join("\n"));
                    symbols.push(WikiSymbol {
                        name: name.to_string(),
                        kind: kind.to_string(),
                        line: node.start_position().row + 1,
                        signature,
                        documentation,
                    });
                }
            }
        }
        for i in (0..node.child_count()).rev() {
            if let Some(child) = node.child(i) {
                stack.push(child);
            }
        }
    }
    symbols.sort_by(|a, b| (a.line, &a.name, &a.kind).cmp(&(b.line, &b.name, &b.kind)));
    let limitation = if tree.root_node().has_error() {
        Some("Syntax errors may reduce detected symbols".into())
    } else {
        Some("Dynamic calls, imports, and runtime relationships are not resolved".into())
    };
    WikiParseResult {
        language: language.into(),
        symbols,
        limitation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn detects_functions_deterministically() {
        let result = analyze("src/main.rs", "fn hello() {}");
        assert_eq!(result.language, "Rust");
        assert_eq!(result.symbols[0].name, "hello");
        assert!(result.symbols[0].signature.contains("fn hello"));
    }

    #[test]
    fn captures_types_signatures_and_doc_comments() {
        let rust = analyze("lib.rs", "/// API docs\npub struct Item;\nimpl Item {\n pub fn get(&self, id: u32) -> bool { true }\n}");
        assert!(rust
            .symbols
            .iter()
            .any(|s| s.name == "Item" && s.documentation.as_deref() == Some("/// API docs")));
        assert!(rust.symbols.iter().any(|s| s.name == "get"
            && s.signature.contains("id: u32")
            && s.signature.contains("-> bool")));

        let ts = analyze("mod.ts", "export interface Box<T> { value: T }\nexport function make(x: number): Box<number> { return {value:x}; }");
        assert!(ts.symbols.iter().any(|s| s.name == "Box"));
        assert!(ts.symbols.iter().any(|s| s.name == "make"
            && s.signature.contains("x: number")
            && s.signature.contains("Box<number>")));
    }

    #[test]
    fn captures_supported_language_declarations_and_locations() {
        for (path, code, expected) in [
            ("a.js", "class Thing {}\nfunction go(x) {}", "Thing"),
            ("a.php", "<?php class Thing {} function go($x) {}", "Thing"),
            (
                "a.py",
                "class Thing:\n    pass\ndef go(x):\n    pass",
                "Thing",
            ),
            ("a.swift", "struct Thing {}\nfunc go(x: Int) {}", "Thing"),
            ("a.sql", "CREATE TABLE Thing (id INT);", "Thing"),
        ] {
            let result = analyze(path, code);
            assert!(
                result.symbols.iter().any(|s| s.name == expected),
                "{path}: {:?}",
                result.symbols
            );
            assert!(result.symbols.iter().all(|s| s.line > 0));
        }
    }

    #[test]
    fn dynamic_behavior_is_not_inferred_as_static_relationships() {
        let result = analyze(
            "a.js",
            "const target = loadName();\nfunction run() { return target; }",
        );
        assert!(result
            .symbols
            .iter()
            .all(|s| !s.kind.contains("relationship")));
        assert!(result
            .limitation
            .as_deref()
            .is_some_and(|text| text.contains("Dynamic")));
    }
}
