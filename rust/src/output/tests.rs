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
fn a_list_in_a_terminal_colours_each_part_and_keeps_codes_of_a_comment_out() {
    let report = report("// TODO(ana, 2027-01-01): red \u{1b}[31m\u{9b}2Jdone\n");
    let found: Vec<&Found> = report.found.iter().collect();

    let text = list_text(&report, &found, None, Colour(true));

    assert_eq!(
        text,
        "\x1b[1ma.rs:1\x1b[0m  \
         \x1b[1;31m45 days late\x1b[0m  \
         \x1b[1;35mTODO\x1b[0m  \
         red  [31m 2Jdone  \
         \x1b[36mana\x1b[0m\n\
         \n\
         \x1b[1m1 marker\x1b[0m: \x1b[1;31m1 overdue\x1b[0m. \x1b[2mFiles checked: 1.\x1b[0m\n"
    );
}

#[test]
fn each_state_has_its_colour_in_headings_and_lines() {
    let report = report(
        "// TODO(2027-01-01): a\n\
         // TODO(due=2027-03-02): b\n\
         // TODO(2027-05-01): c\n\
         // TODO: d\n",
    );
    let found: Vec<&Found> = report.found.iter().collect();

    let text = list_text(&report, &found, Some(GroupBy::Status), Colour(true));

    for wanted in [
        "\x1b[1;31mOverdue (1)\x1b[0m\n",
        "\x1b[1;33mReady (1)\x1b[0m\n",
        "\x1b[1;34mDeferred (1)\x1b[0m\n",
        "\x1b[1mUnscheduled (1)\x1b[0m\n",
        "\x1b[1;33m1 day left  \x1b[0m",
        "\x1b[1;34min 61 days  \x1b[0m",
        "\x1b[2munscheduled \x1b[0m",
        "\x1b[2m1 unscheduled\x1b[0m.",
    ] {
        assert!(text.contains(wanted), "{wanted:?}: {text:?}");
    }
}

fn problem(level: Level, message: &str) -> Problem {
    Problem {
        path: "a.rs".to_string(),
        line: 1,
        level,
        message: message.to_string(),
        bad_date: false,
    }
}

#[test]
fn problems_in_a_terminal_colour_the_place_the_level_the_word_and_the_counts() {
    let report = report("");
    let all = [Level::Error, Level::Warn, Level::Info].map(|level| problem(level, "TODO: m: n"));

    let text = problems_text(&report, &all.iter().collect::<Vec<_>>(), Colour(true));

    assert_eq!(
        text,
        "\x1b[1ma.rs:1\x1b[0m: \x1b[1;31merror\x1b[0m: \x1b[1mTODO\x1b[0m: m: n\n\
         \x1b[1ma.rs:1\x1b[0m: \x1b[1;33mwarn\x1b[0m: \x1b[1mTODO\x1b[0m: m: n\n\
         \x1b[1ma.rs:1\x1b[0m: \x1b[1;34minfo\x1b[0m: \x1b[1mTODO\x1b[0m: m: n\n\
         \n\
         \x1b[1;31m1 error\x1b[0m, \x1b[1;33m1 warning\x1b[0m, \x1b[1;34m1 info\x1b[0m. \
         \x1b[2mFiles checked: 1.\x1b[0m\n"
    );
}

#[test]
fn a_count_of_zero_is_dim() {
    let report = report("");
    let one = problem(Level::Warn, "TODO: m");

    let text = problems_text(&report, &[&one], Colour(true));

    assert!(
        text.ends_with(
            "\x1b[2m0 errors\x1b[0m, \x1b[1;33m1 warning\x1b[0m, \x1b[2m0 info\x1b[0m. \
             \x1b[2mFiles checked: 1.\x1b[0m\n"
        ),
        "{text:?}"
    );
}

#[test]
fn no_problems_is_green() {
    let text = problems_text(&report(""), &[], Colour(true));

    assert_eq!(
        text,
        "\x1b[1;32mNo problems.\x1b[0m \x1b[2mFiles checked: 1.\x1b[0m\n"
    );
}
