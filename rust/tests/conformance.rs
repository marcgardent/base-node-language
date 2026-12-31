//! The texts every implementation reads the same: those of `conformance/` parse as its manifest says. What a destination accepts of them is checked
//! with its host library.

use std::fs;
use std::path::Path;

use base_node::{format_source, header, parse, ReadOptions, Syntax};

/// Every `.bn` of `conformance/` is in `manifest.json`, which says what it holds: its types, its
/// graphs with their inputs and outputs, and whether it is already in canonical form
/// (python/tests/test_conformance.py checks the same).
#[test]
fn the_manifest_says_what_each_text_holds() {
    let dir = Path::new("../conformance");
    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(dir.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["version"], "1.0");
    let entries = manifest["files"].as_array().unwrap();
    assert!(entries.len() >= 3);

    let mut listed: Vec<&str> = entries
        .iter()
        .map(|e| e["file"].as_str().unwrap())
        .collect();
    listed.sort_unstable();
    let mut on_disk: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".bn"))
        .collect();
    on_disk.sort_unstable();
    assert_eq!(
        listed, on_disk,
        "manifest.json and the .bn files of conformance/ differ"
    );

    for entry in entries {
        let filename = entry["file"].as_str().unwrap();
        let src = fs::read_to_string(dir.join(filename)).unwrap();
        let file = parse(&src, filename, ReadOptions::default())
            .unwrap_or_else(|e| panic!("Parse error on conformance {filename}: {e}"));

        let types: Vec<&str> = file.types.iter().map(|t| t.name()).collect();
        let expected_types: Vec<&str> = entry["types"]
            .as_array()
            .map(|t| t.iter().map(|n| n.as_str().unwrap()).collect())
            .unwrap_or_default();
        assert_eq!(types, expected_types, "{filename}: types");

        let expected_graphs = entry["graphs"].as_array().unwrap();
        assert_eq!(
            file.graphs.len() as u64,
            entry["graphs_count"].as_u64().unwrap(),
            "{filename}: graphs_count"
        );
        assert_eq!(
            file.graphs.len(),
            expected_graphs.len(),
            "{filename}: graphs"
        );
        for (g, expected) in file.graphs.iter().zip(expected_graphs) {
            assert_eq!(
                g.name,
                expected["name"].as_str().unwrap(),
                "{filename}: graph name"
            );
            assert_eq!(
                g.kind,
                expected["kind"].as_str().unwrap(),
                "{filename}: {}",
                g.name
            );
            let ports = |params: &[base_node::ast::Param]| -> Vec<(String, String)> {
                params
                    .iter()
                    .map(|p| (p.name.clone(), p.type_name.clone()))
                    .collect()
            };
            let expected_ports = |key: &str| -> Vec<(String, String)> {
                expected[key]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|p| {
                        (
                            p["name"].as_str().unwrap().to_owned(),
                            p["type"].as_str().unwrap().to_owned(),
                        )
                    })
                    .collect()
            };
            assert_eq!(
                ports(&g.params),
                expected_ports("inputs"),
                "{filename}: {} inputs",
                g.name
            );
            assert_eq!(
                ports(&g.outputs),
                expected_ports("outputs"),
                "{filename}: {} outputs",
                g.name
            );
        }

        let formatted = format_source(&src, filename, ReadOptions::default(), Syntax::Bn)
            .unwrap_or_else(|e| panic!("Formatting error on conformance {filename}: {e}"));
        assert_eq!(
            formatted == src,
            entry["canonically_formatted"].as_bool().unwrap(),
            "{filename}: canonically_formatted"
        );
        assert_eq!(
            format_source(&formatted, filename, ReadOptions::default(), Syntax::Bn).unwrap(),
            formatted,
            "{filename}: canonical formatting is not idempotent"
        );
    }
}

/// `name < … > (`: a call with types, or comparisons where name holds a value
/// (python/tests/test_conformance.py reads the same cases).
#[test]
fn chevrons_read_as_python_reads_them() {
    read_as_written("../conformance/chevron-cases.json");
}

/// `Name[SETTING, key: value](inputs)`: a call's settings, read and laid out as
/// python/tests/test_conformance.py does.
#[test]
fn settings_in_brackets_read_as_python_reads_them() {
    read_as_written("../conformance/bracket-cases.json");
}

/// Strings with escapes, inf and nan, sets of enum values: read and printed back as
/// python/tests/test_conformance.py does.
#[test]
fn exact_values_read_as_python_reads_them() {
    read_as_written("../conformance/exact-cases.json");
}

/// `record`, `enum`, `with` and `match`: read and laid out as python/tests/test_conformance.py does,
/// and their .bny goes there and back.
#[test]
fn records_enums_with_match_read_as_python_reads_them() {
    let path = "../conformance/game-cases.json";
    read_as_written(path);
    let corpus: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    for case in corpus["cases"].as_array().unwrap() {
        let Some(formatted) = case["formatted"].as_str() else {
            continue;
        };
        let name = case["name"].as_str().unwrap();
        let bny = format_source(formatted, "case.bn", ReadOptions::default(), Syntax::Bny)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let back = format_source(
            &bny,
            "case.bny",
            ReadOptions {
                syntax: Syntax::Bny,
                ..Default::default()
            },
            Syntax::Bn,
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(back, formatted, "{name}");
    }
}

/// `@look`, `@frame` and a host's annotations: read and printed as python/tests/test_conformance.py
/// does, and their .bny goes there and back.
#[test]
fn annotations_read_as_python_reads_them() {
    let path = "../conformance/annotation-cases.json";
    let corpus: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let mut bn_cases = Vec::new();
    for case in corpus["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        if case["syntax"].as_str() == Some("bny") {
            let bn = format_source(
                text,
                "case.bny",
                ReadOptions {
                    syntax: Syntax::Bny,
                    ..Default::default()
                },
                Syntax::Bn,
            )
            .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(bn, case["formatted"].as_str().unwrap(), "{name}");
            continue;
        }
        bn_cases.push(case.clone());
        let Some(formatted) = case["formatted"].as_str() else {
            continue;
        };
        if case["bny"].as_bool() == Some(false) {
            continue;
        }
        let bny = format_source(formatted, "case.bn", ReadOptions::default(), Syntax::Bny)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let back = format_source(
            &bny,
            "case.bny",
            ReadOptions {
                syntax: Syntax::Bny,
                ..Default::default()
            },
            Syntax::Bn,
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(back, formatted, "{name}");
    }
    read_cases(&bn_cases);
}

/// The cases of a file of conformance/: each prints back as `formatted`, or is refused at `error`
/// with `message` and `code`.
fn read_as_written(path: &str) {
    let corpus: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    read_cases(corpus["cases"].as_array().unwrap());
}

/// Cases of conformance/, each a whole `text` of .bn: as `read_as_written`.
fn read_cases(cases: &[serde_json::Value]) {
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        if let Some(error) = case["error"].as_str() {
            let e = parse(text, "case.bn", ReadOptions::default()).expect_err(name);
            let d = &e.diagnostics[0];
            assert_eq!(format!("{}:{}", d.line, d.col), error, "{name}");
            if let Some(message) = case["message"].as_str() {
                assert_eq!(d.message, message, "{name}");
            }
            assert_eq!(d.code, case["code"].as_str().unwrap_or("syntax"), "{name}");
        } else {
            let formatted = format_source(text, "case.bn", ReadOptions::default(), Syntax::Bn)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(formatted, case["formatted"].as_str().unwrap(), "{name}");
        }
    }
}

/// The errors of conformance/message-cases.json: refused where and as Python refuses them.
#[test]
fn errors_are_worded_as_python_words_them() {
    read_as_written("../conformance/message-cases.json");
}

/// Each error of conformance/code-cases.json with its code, as python/tests/test_conformance.py
/// reads it.
#[test]
fn errors_have_the_codes_python_gives_them() {
    let corpus: serde_json::Value =
        serde_json::from_str(&fs::read_to_string("../conformance/code-cases.json").unwrap())
            .unwrap();
    for case in corpus["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        let options = ReadOptions {
            syntax: match case["syntax"].as_str().unwrap() {
                "bny" => Syntax::Bny,
                _ => Syntax::Bn,
            },
            ..Default::default()
        };
        let e = match case["read"].as_str().unwrap() {
            "header" => header(text, "case", options).map(|_| ()),
            _ => parse(text, "case", options).map(|_| ()),
        }
        .expect_err(name);
        let errors: Vec<String> = e
            .diagnostics
            .iter()
            .map(|d| format!("{}:{} {}", d.line, d.col, d.code))
            .collect();
        assert_eq!(serde_json::json!(errors), case["errors"], "{name}");
    }
}

#[test]
fn test_versioning() {
    // The crate's version is Cargo.toml's
    assert_eq!(base_node::VERSION, env!("CARGO_PKG_VERSION"));
    assert_eq!(base_node::EDITION, "2026");
}

#[test]
fn a_missing_tree_kind_names_no_kind() {
    // The kinds of tree are a host's: the core says only that one is expected
    let e = parse(
        "12 graph g() -> Float {\n  return 1.0\n}\n",
        "g.bn",
        ReadOptions::default(),
    )
    .unwrap_err();
    assert_eq!(e.diagnostics[0].message, "expected tree kind, found '12'");
}

#[test]
fn a_graph_marked_deprecated_is_read_and_written_back() {
    // The mark is a setting of the graph, with no grammar of its own: whoever checks the calls
    // of a text warns of it (a host library's checker)
    let src = "kind(deprecated: \"use twice\") graph double(x: Float) -> Float {\n  return x * 2.0\n}\n\n\
               kind(deprecated: true) graph half(x: Float) -> Float {\n  return x / 2.0\n}\n";
    let file = parse(src, "old.bn", ReadOptions::default()).unwrap();
    let said: Vec<_> = file
        .graphs
        .iter()
        .map(|g| (g.settings[0].name.as_deref(), &g.settings[0].value))
        .collect();
    assert!(matches!(
        said[0],
        (Some("deprecated"), base_node::ast::Expr::String(s)) if s.value == "use twice"
    ));
    assert!(matches!(
        said[1],
        (Some("deprecated"), base_node::ast::Expr::Bool(b)) if b.value
    ));
    assert_eq!(
        format_source(src, "old.bn", ReadOptions::default(), Syntax::Bn).unwrap(),
        src
    );
}
