//! The layout the printer gives a text: the cases of conformance/printer-cases.json, read by
//! python/tests/test_printer.py too. Each case prints as `formatted`, and printing that again
//! changes nothing.

use std::fs;

use base_node::{format_source, ReadOptions, Syntax};

#[test]
fn the_printer_lays_texts_out_as_python_does() {
    let corpus: serde_json::Value =
        serde_json::from_str(&fs::read_to_string("../conformance/printer-cases.json").unwrap())
            .unwrap();
    let cases = corpus["cases"].as_array().unwrap();
    assert!(!cases.is_empty());
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let text = case["text"].as_str().unwrap();
        let formatted = case["formatted"].as_str().unwrap();
        let printed = format_source(text, "case.bn", ReadOptions::default(), Syntax::Bn)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(printed, formatted, "{name}");
        assert_eq!(
            format_source(&printed, "case.bn", ReadOptions::default(), Syntax::Bn).unwrap(),
            formatted,
            "{name}: not a fixed point"
        );
    }
}
