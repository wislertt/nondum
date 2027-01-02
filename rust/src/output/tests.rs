use std::ffi::OsStr;
use std::path::Path;
use std::sync::Arc;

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
            project: None,
            github: None,
            syntax: Vec::new(),
            date: None,
        })
        .collect();
    Report {
        configs: vec![Arc::new(config)],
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

fn shown(report: &Report, layout: Layout, colour: bool) -> String {
    let found: Vec<&Found> = report.found.iter().collect();
    list_text(report, &found, &layout, Colour(colour))
}

fn layout(width: usize) -> Layout {
    Layout {
        look: Look::List,
        group_by: Vec::new(),
        body: true,
        width,
        cut: true,
    }
}

#[test]
fn a_list_in_a_terminal_colours_each_part_and_keeps_codes_of_a_comment_out() {
    let report = report("// TODO(ana, 2027-01-01): red \u{1b}[31m\u{9b}2Jdone\n// so \u{1b}[2J\n");

    let text = shown(&report, layout(40), true);

    assert_eq!(
        text,
        "\x1b[31m●\x1b[0m \x1b[2mTODO\x1b[0m  \x1b[1mred  [31m 2Jdone\x1b[0m    \
         \x1b[31m45 days late\x1b[0m\n\
         \x20 so  [2J\n\
         \x20 \x1b[2mana\x1b[0m\x1b[2m · \x1b[0m\x1b[2ma.rs:1\x1b[0m\n\
         \n\
         \x1b[1m1 marker\x1b[0m: \x1b[31m1 overdue\x1b[0m. \x1b[2mFiles checked: 1.\x1b[0m\n"
    );
}

#[test]
fn a_deferred_marker_is_dim_on_every_line() {
    let report = report("// TODO(ana, 2027-05-01): c\n// why\n");

    let text = shown(&report, layout(30), true);

    assert!(
        text.starts_with(
            "\x1b[2m○\x1b[0m \x1b[2mTODO\x1b[0m  \x1b[2mc\x1b[0m           \x1b[2min 61 days\x1b[0m\n\
             \x20 \x1b[2mwhy\x1b[0m\n\
             \x20 \x1b[2mana\x1b[0m\x1b[2m · \x1b[0m\x1b[2ma.rs:1\x1b[0m\n"
        ),
        "{text:?}"
    );
}

#[test]
fn each_state_has_its_colour_in_headings_marks_and_counts() {
    let mut report = report(
        "// TODO(2027-01-01): a\n\
         // TODO(due=2027-03-02): b\n\
         // TODO(2027-05-01): c\n\
         // TODO: d\n\
         // TODO: e\n",
    );
    report.found[4].syntax.push(problem(Level::Warn, "TODO: m"));
    let grouped = Layout {
        group_by: vec![GroupBy::Status],
        ..layout(80)
    };

    let text = shown(&report, grouped, true);

    for (code, heading, count) in [
        ("33", "Syntax error", "1 syntax error"),
        ("31", "Overdue", "1 overdue"),
        ("33", "Ready", "1 ready"),
        ("2", "Unscheduled", "1 unscheduled"),
        ("2", "Deferred", "1 deferred"),
    ] {
        let heading = format!("\x1b[{code}m{heading}\x1b[0m \x1b[2m1\x1b[0m\n\n\x1b[{code}m");
        assert!(text.contains(&heading), "{heading:?}: {text:?}");
        let count = format!("\x1b[{code}m{count}\x1b[0m");
        assert!(text.contains(&count), "{count:?}: {text:?}");
    }
    assert!(
        text.ends_with("\x1b[2mWhat is wrong with the syntax:\x1b[0m \x1b[36mnondum lint\x1b[0m\n"),
        "{text:?}"
    );
}

#[test]
fn a_heading_of_several_groupings_has_bold_names_and_dim_dots() {
    let grouped = Layout {
        group_by: vec![GroupBy::Owner, GroupBy::Marker, GroupBy::Status],
        ..layout(30)
    };

    let text = shown(&report("// TODO(ana, 2027-02-20): a\n"), grouped, true);

    assert!(
        text.starts_with(
            "\x1b[1mana\x1b[0m\x1b[2m · \x1b[0m\x1b[1mTODO\x1b[0m\x1b[2m · \x1b[0m\
             \x1b[33mReady\x1b[0m \x1b[2m1\x1b[0m\n\n\
             \x1b[33m●\x1b[0m \x1b[1ma\x1b[0m                \x1b[33m5 days left"
        ),
        "{text:?}"
    );
}

#[test]
fn what_does_not_fit_in_a_terminal_is_cut_by_characters() {
    let report = report("// TODO: größer als die Zeile\n// größer als die Zeile\n");

    let text = shown(&report, layout(30), false);

    assert_eq!(
        text.lines().take(2).collect::<Vec<_>>(),
        ["● TODO  größer a…  unscheduled", "  größer als die Zeile"]
    );
    let text = shown(&report, layout(14), false);
    assert_eq!(text.lines().nth(1), Some("  größer als…"));
}

#[test]
fn a_narrow_terminal_cuts_the_title_and_never_the_timing() {
    let report = report("// TODO(ana, 2027-01-01): drop the old flag\n// why it has to go now\n");

    let text = shown(&report, layout(20), false);

    assert_eq!(
        text.lines().take(3).collect::<Vec<_>>(),
        [
            "● TODO  …  45 days late",
            "  why it has to go…",
            "  ana · a.rs:1",
        ]
    );
    for width in [0, 1] {
        let text = shown(&report, layout(width), false);
        assert!(text.contains("45 days late"), "{text:?}");
    }
}

#[test]
fn a_wide_terminal_is_laid_out_at_100() {
    let report = report("// TODO: a\n");

    let text = shown(&report, layout(150), false);

    let first = text.lines().next().expect("a line");
    assert_eq!(first.chars().count(), 100, "{first:?}");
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

fn checked(look: Look, width: usize) -> Layout {
    Layout {
        look,
        body: false,
        ..layout(width)
    }
}

#[test]
fn a_check_in_a_terminal_colours_the_mark_level_and_timing_by_the_level() {
    let mut report = report("// TODO: a\n// TODO(2027-05-01): b\n");
    report.found[0].date = Some(problem(Level::Info, "TODO: unscheduled: a"));

    let text = shown(&report, checked(Look::Check, 40), true);

    assert_eq!(
        text,
        "\x1b[2m●\x1b[0m \x1b[2minfo\x1b[0m   \x1b[2mTODO\x1b[0m  \x1b[1ma\x1b[0m\
         \x20            \x1b[2munscheduled\x1b[0m\n\
         \x20        \x1b[2ma.rs:1\x1b[0m\n\
         \n\
         \x1b[2m○\x1b[0m        \x1b[2mTODO\x1b[0m  \x1b[2mb\x1b[0m\
         \x20             \x1b[2min 61 days\x1b[0m\n\
         \x20        \x1b[2ma.rs:2\x1b[0m\n\
         \n\
         \x1b[2m1 info (unscheduled)\x1b[0m, \x1b[2m1 deferred\x1b[0m. \
         \x1b[2mFiles checked: 1.\x1b[0m\n"
    );
}

#[test]
fn a_raised_level_colours_the_count_of_its_state_too() {
    let mut report = report("// TODO: a\n");
    report.found[0].date = Some(problem(Level::Error, "TODO: unscheduled: a"));

    let text = shown(&report, checked(Look::Check, 40), true);

    assert!(
        text.contains("\x1b[31m1 error (unscheduled)\x1b[0m"),
        "{text:?}"
    );
}

#[test]
fn lint_ends_with_the_verdict_and_keeps_codes_of_a_message_out() {
    let mut report = report("// TODO: a\n");
    report.found[0]
        .syntax
        .push(problem(Level::Warn, "TODO: m \u{1b}[2J"));
    report.found[0].date = Some(problem(Level::Error, "TODO: unscheduled: a"));

    let text = shown(&report, checked(Look::Lint, 40), true);

    assert!(
        text.contains("\n         m  [2J\n         \x1b[2ma.rs:1\x1b[0m\n"),
        "{text:?}"
    );
    assert!(
        text.ends_with(
            "\n\n\x1b[2m0 errors\x1b[0m, \x1b[33m1 warning\x1b[0m, \x1b[2m0 info\x1b[0m. \
             \x1b[2mFiles checked: 1.\x1b[0m\n"
        ),
        "{text:?}"
    );
}

#[test]
fn a_narrow_check_cuts_the_title_by_the_level_column_too() {
    let report = report("// TODO: größer als die Zeile\n");

    let text = shown(&report, checked(Look::Check, 37), false);

    assert_eq!(
        text.lines().next(),
        Some("●        TODO  größer a…  unscheduled")
    );
}

#[test]
fn no_problems_is_green() {
    let text = shown(&report(""), checked(Look::Lint, 80), true);

    assert_eq!(
        text,
        "\x1b[1;32mNo problems.\x1b[0m \x1b[2mFiles checked: 1.\x1b[0m\n"
    );
}
