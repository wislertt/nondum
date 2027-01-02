use std::path::Path;

use jiff::civil::{Date, date};
use rstest::rstest;

use super::SyntaxError::*;
use super::*;
use crate::scanner::{language_for, scan};

fn rules() -> Rules {
    let dated = Rule {
        days: 14,
        from_defer: true,
        forbidden: false,
    };
    let undated = Rule {
        from_defer: false,
        ..dated
    };
    let forbidden = Rule {
        forbidden: true,
        ..dated
    };
    [
        ("TODO", dated),
        ("WAITING", dated),
        ("SOMEDAY", undated),
        ("XXX", forbidden),
    ]
    .map(|(word, rule)| (word.to_string(), rule))
    .into()
}

fn comment(line: usize, indent: usize, text: &str) -> Comment {
    Comment {
        line,
        indent,
        code_before: false,
        code_after: false,
        lines: text.split('\n').map(str::to_string).collect(),
    }
}

fn one(text: &str) -> Marker {
    let mut found = parse(&[comment(1, 0, text)], &rules());
    assert_eq!(found.len(), 1, "{text}");
    found.remove(0)
}

fn ymd(text: &str) -> Date {
    text.parse().unwrap()
}

#[rstest]
#[case("TODO: title", None, None, None)]
#[case("TODO:title", None, None, None)]
#[case("TODO(ana): title", Some("ana"), None, None)]
#[case(
    "TODO(2027-03-01): title",
    None,
    Some("2027-03-01"),
    Some("2027-03-15")
)]
#[case(
    "TODO(ana, 2027-03-01): title",
    Some("ana"),
    Some("2027-03-01"),
    Some("2027-03-15")
)]
#[case("TODO(due=2027-04-01): title", None, None, Some("2027-04-01"))]
#[case(
    "TODO(ana, 2027-03-01, due=2027-03-01): title",
    Some("ana"),
    Some("2027-03-01"),
    Some("2027-03-01")
)]
#[case("TODO(owner=ana): title", Some("ana"), None, None)]
#[case(
    "TODO(defer=2027-03-01): title",
    None,
    Some("2027-03-01"),
    Some("2027-03-15")
)]
#[case(
    "TODO(defer=2027-03-01, owner=ana): title",
    Some("ana"),
    Some("2027-03-01"),
    Some("2027-03-15")
)]
#[case(
    "TODO(ana, defer=2027-03-01): title",
    Some("ana"),
    Some("2027-03-01"),
    Some("2027-03-15")
)]
#[case(
    "TODO( ana ,due = 2027-04-01 ): title",
    Some("ana"),
    None,
    Some("2027-04-01")
)]
#[case("TODO(A_b-2): title", Some("A_b-2"), None, None)]
#[case("SOMEDAY(2027-03-01): title", None, Some("2027-03-01"), None)]
#[case("SOMEDAY(due=2027-04-01): title", None, None, Some("2027-04-01"))]
fn valid_syntax(
    #[case] text: &str,
    #[case] owner: Option<&str>,
    #[case] defer: Option<&str>,
    #[case] due: Option<&str>,
) {
    let marker = one(text);
    assert_eq!(marker.errors, []);
    assert_eq!(marker.title, "title");
    assert_eq!(marker.owner.as_deref(), owner);
    assert_eq!(marker.defer, defer.map(ymd));
    assert_eq!(marker.due, due.map(ymd));
}

#[rstest]
#[case("todo x")]
#[case("Todo")]
#[case("todo : x")]
#[case("todo - x")]
#[case("todos: x")]
#[case("tood: x")]
#[case("xxx: a forbidden word in lower case")]
#[case("see the TODO list")]
#[case("TODOS: x")]
#[case("TODO_LIST: x")]
#[case("- TODO: x")]
#[case("FIXME: not a marker in these rules")]
#[case("")]
fn ordinary_text(#[case] text: &str) {
    assert_eq!(parse(&[comment(1, 0, text)], &rules()), []);
}

#[rstest]
#[case("TODO fix this", vec![MissingColon])]
#[case("TODO", vec![MissingColon, MissingTitle])]
#[case("TODO - fix", vec![MissingColon])]
#[case("TODO(ana) fix", vec![MissingColon])]
#[case("TODO (ana): x", vec![StraySpace])]
#[case("TODO : x", vec![StraySpace])]
#[case("TODO(ana) : x", vec![StraySpace])]
#[case("TODO(ana: x", vec![UnclosedParen])]
#[case("TODO(): x", vec![EmptyParens])]
#[case("TODO(ana,): x", vec![EmptyField])]
#[case("TODO:", vec![MissingTitle])]
#[case("TODO(ana):   ", vec![MissingTitle])]
#[case("TODO(2027-3-01): x", vec![BadDate("2027-3-01".into())])]
#[case("TODO(2027-02-30): x", vec![BadDate("2027-02-30".into())])]
#[case("TODO(due=soon): x", vec![BadDate("soon".into())])]
#[case("TODO(defer=): x", vec![BadDate("".into())])]
#[case("TODO(when=2027-03-01): x", vec![UnknownField("when".into())])]
#[case("TODO(#123): x", vec![BadOwner("#123".into())])]
#[case("TODO(owner=2027-03-01): x", vec![BadOwner("2027-03-01".into())])]
#[case("TODO(ana bo): x", vec![BadOwner("ana bo".into())])]
#[case("TODO(ana, bo): x", vec![RepeatedField("owner")])]
#[case("TODO(ana, owner=bo): x", vec![RepeatedField("owner")])]
#[case("TODO(2027-03-01, defer=2027-03-02): x", vec![RepeatedField("defer")])]
#[case("TODO(due=2027-03-01, due=2027-03-02): x", vec![RepeatedField("due")])]
#[case("TODO(2027-03-01, 2027-04-01): x", vec![SecondDate])]
#[case("TODO(2027-03-01, ana): x", vec![OwnerAfterDate])]
#[case("TODO(owner=ana, 2027-03-01): x", vec![PositionAfterKey])]
#[case("TODO(due=2027-04-01, ana): x", vec![PositionAfterKey])]
#[case("TODO(2027-03-01, due=2027-02-28): x", vec![DueBeforeDefer])]
fn syntax_errors(#[case] text: &str, #[case] errors: Vec<SyntaxError>) {
    assert_eq!(one(text).errors, errors);
}

#[rstest]
#[case("todo: x", vec![])]
#[case("Todo: x", vec![])]
#[case("toDO:x", vec![])]
#[case("todo(ana): x", vec![])]
#[case("todo(ana) x", vec![MissingColon])]
fn a_marker_word_in_the_wrong_case(#[case] text: &str, #[case] more: Vec<SyntaxError>) {
    let marker = one(text);
    let written = text.split([':', '(']).next().unwrap().to_string();

    assert_eq!(marker.word, "TODO");
    assert_eq!(marker.title, "x");
    assert_eq!(marker.errors, [vec![WrongCase(written)], more].concat());
}

// A marker with an error keeps every date it can, so the reminder is not lost.
#[rstest]
#[case("TODO(2027-03-01) x", "2027-03-01", "2027-03-15")]
#[case("TODO (2027-03-01): x", "2027-03-01", "2027-03-15")]
#[case("TODO(2027-03-01: x", "2027-03-01", "2027-03-15")]
#[case("TODO(2027-03-01, ana): x", "2027-03-01", "2027-03-15")]
#[case("TODO(owner=ana, 2027-03-01): x", "2027-03-01", "2027-03-15")]
#[case("TODO(2027-04-01, 2027-03-01): x", "2027-03-01", "2027-03-15")]
#[case(
    "TODO(defer=2027-03-01, defer=2027-04-01): x",
    "2027-03-01",
    "2027-03-15"
)]
fn errors_keep_the_earliest_date(#[case] text: &str, #[case] defer: &str, #[case] due: &str) {
    let marker = one(text);
    assert_eq!(marker.defer, Some(ymd(defer)));
    assert_eq!(marker.due, Some(ymd(due)));
    assert_eq!(marker.title, "x");
}

#[test]
fn a_due_date_past_the_calendar_stops_at_its_end() {
    assert_eq!(one("TODO(9999-12-30): x").due, Some(date(9999, 12, 31)));
}

fn line(number: usize, text: &str) -> Comment {
    comment(number, 4, text)
}

fn first(comments: &[Comment]) -> Marker {
    parse(comments, &rules()).remove(0)
}

#[test]
fn body_is_the_comment_lines_directly_below() {
    let marker = first(&[line(1, "TODO: t"), line(2, "one"), line(3, "two")]);
    assert_eq!(marker.body, "one\ntwo");
    assert_eq!((marker.line, marker.end_line), (1, 3));
}

#[test]
fn a_block_comment_holds_its_marker_and_body() {
    let marker = first(&[comment(5, 0, "\nTODO: t\n  one\n\nnot body")]);
    assert_eq!(marker.body, "one");
    assert_eq!((marker.line, marker.end_line), (6, 7));
}

#[rstest]
#[case::code_between(line(3, "later"))]
#[case::empty_line(line(4, "later"))]
#[case::no_text(line(2, ""))]
#[case::other_indent(comment(2, 8, "later"))]
#[case::another_marker(line(2, "WAITING: other"))]
#[case::another_marker_in_the_wrong_case(line(2, "waiting: other"))]
#[case::after_code(Comment { code_before: true, ..line(2, "later") })]
fn body_ends(#[case] next: Comment) {
    let marker = first(&[line(1, "TODO: t"), next]);
    assert_eq!(marker.body, "");
    assert_eq!(marker.end_line, 1);
}

#[test]
fn body_ends_at_code_after_a_comment() {
    let open = Comment {
        code_after: true,
        ..line(1, "TODO: t")
    };
    assert_eq!(first(&[open, line(2, "later")]).body, "");
}

#[test]
fn a_comment_after_code_has_no_body() {
    let tail = Comment {
        code_before: true,
        ..line(1, "TODO: t")
    };
    assert_eq!(first(&[tail, line(2, "later")]).body, "");
}

#[test]
fn every_marker_of_a_run_is_found() {
    let found = parse(&[comment(1, 0, "TODO: a\nmore\nSOMEDAY: b")], &rules());
    let words: Vec<_> = found.iter().map(|m| (m.word.as_str(), m.line)).collect();
    assert_eq!(words, [("TODO", 1), ("SOMEDAY", 3)]);
    assert_eq!(found[0].body, "more");
}

#[rstest]
#[case("TODO: see https://a.example/x.", &["https://a.example/x"])]
#[case("TODO: see (http://a.example/x), then", &["http://a.example/x"])]
#[case("TODO: https://a.example/wiki/A_(b)", &["https://a.example/wiki/A_(b)"])]
#[case("TODO: (https://a.example/A_(b))", &["https://a.example/A_(b)"])]
#[case("TODO: [x](https://a.example/y) <https://b.example>", &["https://a.example/y", "https://b.example"])]
#[case("TODO: `https://a.example/y`!", &["https://a.example/y"])]
#[case("TODO: https://a.example/?q=1&r=2#s ok", &["https://a.example/?q=1&r=2#s"])]
#[case("TODO: #123 and PROJ-123 and https:// alone", &[])]
#[case("TODO: https://b.example https://a.example https://b.example", &["https://b.example", "https://a.example"])]
fn links(#[case] text: &str, #[case] expected: &[&str]) {
    assert_eq!(one(text).links, expected);
}

#[test]
fn links_of_the_body_follow_those_of_the_title() {
    let marker = first(&[
        line(1, "WAITING(2027-03-01): https://a.example"),
        line(2, "https://b.example https://a.example"),
    ]);
    assert_eq!(marker.links, ["https://a.example", "https://b.example"]);
}

// The defer date passes on the day itself, the due date from the day after.
#[rstest]
#[case("TODO: t", "2027-03-01", State::Unscheduled)]
#[case("TODO(2027-03-01): t", "2027-02-28", State::Deferred)]
#[case("TODO(2027-03-01): t", "2027-03-01", State::Ready)]
#[case("TODO(2027-03-01): t", "2027-03-15", State::Ready)]
#[case("TODO(2027-03-01): t", "2027-03-16", State::Overdue)]
#[case("TODO(due=2027-03-15): t", "2027-02-28", State::Deferred)]
#[case("TODO(due=2027-03-15): t", "2027-03-01", State::Ready)]
#[case("TODO(due=2027-03-15): t", "2027-03-15", State::Ready)]
#[case("TODO(due=2027-03-15): t", "2027-03-16", State::Overdue)]
#[case("SOMEDAY(2027-03-01): t", "2030-01-01", State::Ready)]
#[case("SOMEDAY(due=2027-03-15): t", "2027-03-01", State::Ready)]
#[case("SOMEDAY(due=2027-03-15): t", "2027-03-16", State::Overdue)]
#[case("TODO(2027-03-10, due=2027-03-01): t", "2027-03-01", State::Ready)]
#[case("TODO(2027-03-10, due=2027-03-01): t", "2027-03-02", State::Overdue)]
fn state_on_a_day(#[case] text: &str, #[case] today: &str, #[case] state: State) {
    assert_eq!(one(text).state(ymd(today)), state);
}

#[test]
fn due_days_come_from_the_rules() {
    let quick = Rule {
        days: 2,
        from_defer: true,
        forbidden: false,
    };
    let rules = Rules::from([("NOTE".to_string(), quick)]);
    let marker = parse(&[line(1, "NOTE(2027-03-01): t")], &rules).remove(0);
    assert_eq!(marker.due, Some(date(2027, 3, 3)));
}

#[rstest]
#[case("a.rs", "    // TODO: t\n    // one\n    //\n    // not body")]
#[case("a.py", "# TODO: t\n# one\n#\n# not body")]
#[case("a.ts", "/**\n * TODO: t\n * one\n */\n// not body")]
#[case("a.md", "<!-- TODO: t\n     one -->\ntext\n<!-- not body -->")]
fn markers_from_scanned_text(#[case] file: &str, #[case] source: &str) {
    let language = language_for(Path::new(file), &[]).unwrap();
    let found = parse(&scan(language, source.as_bytes()), &rules());
    let read: Vec<_> = found
        .iter()
        .map(|marker| (marker.title.as_str(), marker.body.as_str()))
        .collect();
    assert_eq!(read, [("t", "one")]);
}
