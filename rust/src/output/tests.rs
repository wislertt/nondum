use std::ffi::OsStr;
use std::path::Path;

use super::*;
use crate::config::Config;
use crate::parser;
use crate::scanner::{language_for, scan};

fn report(source: &str) -> Report {
    let config = Config::load(None).expect("the defaults");
    let language = language_for(Path::new("a.rs"), &[]).expect("Rust");
    let found = parser::parse(&scan(language, source.as_bytes()), &config.rules)
        .into_iter()
        .map(|marker| Found {
            path: "a.rs".to_string(),
            marker,
            github: None,
            syntax: Vec::new(),
            date: None,
        })
        .collect();
    Report {
        today: "2027-03-01".parse().expect("a date"),
        found,
        checked: 1,
        unknown: 0,
    }
}

#[test]
fn colour_needs_a_terminal_and_an_unset_or_empty_no_color() {
    let paints = |is_terminal, no_color: Option<&str>| {
        Colour::new(is_terminal, no_color.map(OsStr::new)).paint(RED, "x") != "x"
    };

    assert!(paints(true, None));
    assert!(paints(true, Some("")));
    assert!(!paints(true, Some("1")));
    assert!(!paints(false, None));
}

#[test]
fn a_list_in_a_terminal_colours_the_heading_and_keeps_codes_of_a_comment_out() {
    let report = report("// TODO(2027-01-01): red \u{1b}[31m\u{9b}2Jdone\n");
    let found: Vec<&Found> = report.found.iter().collect();

    let text = list_text(&report, &found, Colour(true));

    assert_eq!(
        text,
        "\x1b[31mOverdue (1)\x1b[0m\n  \
           \x1b[1mred  [31m 2Jdone\x1b[0m\n    \
             \x1b[2mTODO  45 days late, due 2027-01-15      a.rs:1\x1b[0m\n\
         \n\
         1 marker. Files checked: 1.\n"
    );
}

#[test]
fn problems_in_a_terminal_colour_their_level() {
    let report = report("");
    let problem = |level| Problem {
        path: "a.rs".to_string(),
        line: 1,
        level,
        message: "m".to_string(),
        bad_date: false,
    };
    let all = [Level::Error, Level::Warn, Level::Info].map(problem);

    let text = problems_text(&report, &all.iter().collect::<Vec<_>>(), Colour(true));

    assert!(
        text.starts_with(
            "a.rs:1: \x1b[31merror\x1b[0m: m\n\
             a.rs:1: \x1b[33mwarn\x1b[0m: m\n\
             a.rs:1: \x1b[34minfo\x1b[0m: m\n"
        ),
        "{text:?}"
    );
}
