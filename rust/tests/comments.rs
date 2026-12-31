//! Where the formatter puts comments back: the cases of conformance/comment-cases.json, read by
//! python/tests/test_comments.py too.

use std::fs;

use base_node::{format_source, ReadOptions, Syntax};

struct Case {
    name: String,
    syntax: Syntax,
    text: String,
    formatted: String,
}

impl Case {
    fn check(&self, text: &str, expected: &str) {
        let name = &self.name;
        let printed = written(name, text, self.syntax, self.syntax);
        assert_eq!(printed, expected, "{name}");
    }
}

fn corpus() -> serde_json::Value {
    let text = fs::read_to_string("../conformance/comment-cases.json").unwrap();
    serde_json::from_str(&text).unwrap()
}

fn field(case: &serde_json::Value, key: &str) -> String {
    case[key].as_str().unwrap().to_string()
}

/// The syntax of a case and the other one.
fn syntaxes(case: &serde_json::Value) -> (Syntax, Syntax) {
    match case["syntax"].as_str().unwrap() {
        "bny" => (Syntax::Bny, Syntax::Bn),
        _ => (Syntax::Bn, Syntax::Bny),
    }
}

fn cases() -> Vec<Case> {
    corpus()["cases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| Case {
            name: field(c, "name"),
            syntax: syntaxes(c).0,
            text: field(c, "text"),
            formatted: field(c, "formatted"),
        })
        .collect()
}

/// `text`, in `syntax`, as the formatter writes it in `to`.
fn written(name: &str, text: &str, syntax: Syntax, to: Syntax) -> String {
    format_source(
        text,
        "case",
        ReadOptions {
            syntax,
            ..Default::default()
        },
        to,
    )
    .unwrap_or_else(|e| panic!("{name}: {e}"))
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

/// The texts of the cases with a comment at every place of the layout, each with one of its comments
/// and no other.
fn each_alone(case: &Case) -> Vec<String> {
    let mark = match case.syntax {
        Syntax::Bny => "# ",
        Syntax::Bn => "// ",
    };
    if !case.text.contains(&format!("{mark}1 above\n")) {
        return Vec::new();
    }
    let lines: Vec<&str> = case.text.split('\n').collect();
    let alone = |keep: usize| {
        let text: Vec<&str> = lines
            .iter()
            .enumerate()
            .filter_map(|(k, &line)| match bare(line, mark) {
                Some(code) if k != keep => (!code.is_empty()).then_some(code),
                _ => Some(line),
            })
            .collect();
        text.join("\n")
    };
    (0..lines.len())
        .filter(|&keep| bare(lines[keep], mark).is_some())
        .map(alone)
        .collect()
}

#[test]
fn a_comment_alone_stays_in_its_place() {
    let mut checked = 0;
    for case in cases() {
        for text in each_alone(&case) {
            case.check(&text, &text);
            checked += 1;
        }
    }
    assert!(checked > 500, "{checked} places");
}

#[test]
fn each_of_two_twins_is_written_from_the_other() {
    let corpus = corpus();
    let twins = corpus["twins"].as_array().unwrap();
    assert!(!twins.is_empty());
    for twin in twins {
        let name = field(twin, "name");
        let (bn, bny) = (field(twin, "bn"), field(twin, "bny"));
        for (text, syntax) in [(&bn, Syntax::Bn), (&bny, Syntax::Bny)] {
            assert_eq!(&written(&name, text, syntax, Syntax::Bn), &bn, "{name}");
            assert_eq!(&written(&name, text, syntax, Syntax::Bny), &bny, "{name}");
        }
    }
}

#[test]
fn comments_go_where_the_case_says_in_the_other_syntax() {
    let corpus = corpus();
    let conversions = corpus["conversions"].as_array().unwrap();
    assert!(!conversions.is_empty());
    for case in conversions {
        let (name, expected) = (field(case, "name"), field(case, "written"));
        let (syntax, other) = syntaxes(case);
        let text = written(&name, &field(case, "text"), syntax, other);
        assert_eq!(text, expected, "{name}");
        assert_eq!(written(&name, &text, other, other), expected, "{name}");
    }
}

/// Conditionals with a comment at every place of their layout, and with each one alone.
#[test]
fn a_conditional_comes_back_from_the_other_syntax() {
    let mut checked = 0;
    for case in cases() {
        let name = &case.name;
        if !name.starts_with("conditionals") {
            continue;
        }
        let other = match case.syntax {
            Syntax::Bn => Syntax::Bny,
            Syntax::Bny => Syntax::Bn,
        };
        // A comment after a `}` has no .bny spelling: it goes under its block, and stays there
        let spelled = |text: &String| !text.contains("\n}  //");
        let whole = case.text.split('\n').map(|line| match line {
            _ if line.starts_with("}  //") => "}",
            _ => line,
        });
        let whole = whole.collect::<Vec<_>>().join("\n");
        for text in each_alone(&case).into_iter().filter(spelled).chain([whole]) {
            let there = written(name, &text, case.syntax, other);
            assert_eq!(written(name, &there, other, other), there, "{name}");
            assert_eq!(written(name, &there, other, case.syntax), text, "{name}");
            checked += 1;
        }
    }
    assert!(checked > 150, "{checked} texts");
}
