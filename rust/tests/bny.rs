//! .bny, the Pythonic spelling of .bn (docs/proposals/bny.md): the same tree, both ways. The cases
//! of conformance/bny-cases.json and the .bny twins of conformance/ are read by
//! python/tests/test_bny.py too: both implementations print the same texts and give the same
//! errors, at the same places.

use std::fs;
use std::path::Path;

use base_node::errors::UNWRITABLE;
use base_node::{format_file, format_source, header, parse, ReadOptions, Syntax};

const CONFORMANCE: &str = "../conformance";

fn bny(text: &str, name: &str) -> String {
    format_source(
        text,
        name,
        ReadOptions {
            syntax: Syntax::Bny,
            ..Default::default()
        },
        Syntax::Bny,
    )
    .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn bny_to_bn(text: &str, name: &str) -> String {
    format_source(
        text,
        name,
        ReadOptions {
            syntax: Syntax::Bny,
            ..Default::default()
        },
        Syntax::Bn,
    )
    .unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn bn_to_bny(text: &str, name: &str) -> String {
    format_source(text, name, ReadOptions::default(), Syntax::Bny)
        .unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn test_cases() {
    let path = Path::new(CONFORMANCE).join("bny-cases.json");
    let json: serde_json::Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let cases = json["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        if let Some(at) = case["error"].as_str() {
            let e = parse(
                text,
                "case.bny",
                ReadOptions {
                    syntax: Syntax::Bny,
                    ..Default::default()
                },
            )
            .err()
            .unwrap_or_else(|| panic!("{name}: should not parse"));
            let d = &e.diagnostics[0];
            assert_eq!(format!("{}:{}", d.line, d.col), at, "{name}");
            assert_eq!(d.message, case["message"].as_str().unwrap(), "{name}");
            assert_eq!(d.code, "syntax", "{name}");
            continue;
        }
        let formatted = case["formatted"].as_str().unwrap();
        let bn = case["bn"].as_str().unwrap();
        assert_eq!(bny(text, "case.bny"), formatted, "{name}");
        assert_eq!(bny_to_bn(text, "case.bny"), bn, "{name}");
        assert_eq!(bn_to_bny(bn, "case.bn"), formatted, "{name}");
        assert_eq!(
            format_source(bn, "case.bn", ReadOptions::default(), Syntax::Bn).unwrap(),
            bn,
            "{name}"
        );
    }
}

#[test]
fn test_conformance_twins() {
    let mut seen = 0;
    for entry in fs::read_dir(CONFORMANCE).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|s| s.to_str()) != Some("bny") {
            continue;
        }
        seen += 1;
        let name = path.file_name().unwrap().to_str().unwrap();
        let twin = fs::read_to_string(&path).unwrap();
        let bn = fs::read_to_string(path.with_extension("bn")).unwrap();
        assert_eq!(bny(&twin, name), twin, "{name} is canonical");
        assert_eq!(bn_to_bny(&bn, name), twin, "{name} is the .bny of its .bn");
        assert_eq!(
            bny_to_bn(&twin, name),
            format_source(&bn, name, ReadOptions::default(), Syntax::Bn).unwrap(),
            "{name} gives back its .bn"
        );
    }
    assert!(seen >= 3);
}

#[test]
fn test_the_head_of_a_bny() {
    let h = header(
        "# @module waves\n# @edition 2026\n\ngeometry graph g() -> Float:\n    return 1.0\n",
        "h.bny",
        ReadOptions {
            syntax: Syntax::Bny,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(h.module.as_deref(), Some("waves"));
    let e = parse(
        "# @edition 2099\ngeometry graph g() -> Float:\n    return 1.0\n",
        "g.bny",
        ReadOptions {
            syntax: Syntax::Bny,
            ..Default::default()
        },
    )
    .unwrap_err();
    assert!(e.to_string().contains("not an edition"), "{e}");
}

/// What prints a tree writes the pass of an empty block too: its .bny reads back as the same tree.
#[test]
fn test_empty_blocks_printed_from_a_tree() {
    let path = Path::new(CONFORMANCE).join("bny-cases.json");
    let json: serde_json::Value = serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap();
    let mut seen = 0;
    for case in json["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        if !name.starts_with("empty_") {
            continue;
        }
        let tree = parse(
            case["bn"].as_str().unwrap(),
            "case.bn",
            ReadOptions::default(),
        )
        .unwrap();
        let text = format_file(&tree, Syntax::Bny).unwrap();
        let back = parse(
            &text,
            "case.bny",
            ReadOptions {
                syntax: Syntax::Bny,
                ..Default::default()
            },
        )
        .unwrap_or_else(|e| panic!("{name}: {e}\n{text}"));
        assert_eq!(
            format_file(&back, Syntax::Bn).unwrap(),
            format_file(&tree, Syntax::Bn).unwrap(),
            "{name}"
        );
        seen += 1;
    }
    assert_eq!(seen, 2);
}

#[test]
fn test_a_name_bny_keeps_as_a_word_has_no_spelling_there() {
    let text = "geometry graph g(x: Float) -> Float {\n  pass = x\n  return pass\n}\n";
    parse(text, "g.bn", ReadOptions::default()).unwrap();
    let e = format_source(text, "g.bn", ReadOptions::default(), Syntax::Bny).unwrap_err();
    assert!(
        e.to_string().contains("'pass' is a reserved word in .bny")
            && e.diagnostics[0].code == UNWRITABLE,
        "{e}"
    );
}

#[test]
fn test_syntax_of() {
    assert_eq!(Syntax::of("a/b.bny"), Syntax::Bny);
    assert_eq!(Syntax::of("a/b.bn"), Syntax::Bn);
}
