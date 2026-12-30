//! Where the formatter puts comments back: the cases of conformance/comment-cases.json, read by
//! python/tests/test_comments.py too.

use std::fs;

use base_node::{format_source_with, Syntax};

struct Case {
    name: String,
    syntax: Syntax,
    text: String,
    formatted: String,
}

impl Case {
    fn check(&self, text: &str, expected: &str) {
        let name = &self.name;
        let printed = format_source_with(text, "case", self.syntax, self.syntax)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(printed, expected, "{name}");
    }
}

fn cases() -> Vec<Case> {
    let corpus: serde_json::Value =
        serde_json::from_str(&fs::read_to_string("../conformance/comment-cases.json").unwrap())
            .unwrap();
    let field = |c: &serde_json::Value, key: &str| c[key].as_str().unwrap().to_string();
    corpus["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| Case {
            name: field(c, "name"),
            syntax: match c["syntax"].as_str().unwrap() {
                "bny" => Syntax::Bny,
                _ => Syntax::Bn,
            },
            text: field(c, "text"),
            formatted: field(c, "formatted"),
        })
        .collect()
}

#[test]
fn comments_go_where_the_case_says() {
    let cases = cases();
    assert!(!cases.is_empty());
    for case in cases {
        case.check(&case.text, &case.formatted);
        case.check(&case.formatted, &case.formatted);
    }
}

/// `line` without its comment, when it ends with one of a place: `// 3 above`, `// 3 after`, `// end`.
fn bare<'a>(line: &'a str, mark: &str) -> Option<&'a str> {
    let (code, comment) = line.rsplit_once(mark)?;
    let place = comment.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ');
    matches!(place, "above" | "after" | "end").then(|| code.trim_end())
}

#[test]
fn a_comment_alone_stays_in_its_place() {
    let mut checked = 0;
    for case in cases() {
        let mark = match case.syntax {
            Syntax::Bny => "# ",
            Syntax::Bn => "// ",
        };
        // Those with a comment at every place of the layout
        if !case.text.contains(&format!("{mark}1 above\n")) {
            continue;
        }
        let lines: Vec<&str> = case.text.split('\n').collect();
        for keep in 0..lines.len() {
            if bare(lines[keep], mark).is_none() {
                continue;
            }
            let text: Vec<&str> = lines
                .iter()
                .enumerate()
                .filter_map(|(k, &line)| match bare(line, mark) {
                    Some(code) if k != keep => (!code.is_empty()).then_some(code),
                    _ => Some(line),
                })
                .collect();
            let text = text.join("\n");
            case.check(&text, &text);
            checked += 1;
        }
    }
    assert!(checked > 500, "{checked} places");
}
