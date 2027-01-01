use std::ffi::OsStr;

use jiff::civil::Date;
use serde::Serialize;

use crate::config::Level;
use crate::parser::{Marker, State};
use crate::report::{Found, Group, Problem, Report};

// GitHub refuses an issue body over 65536 characters.
const ISSUE_LIMIT: usize = 60_000;
const TITLE_LIMIT: usize = 200;
// Between the longest details and the column of places.
const GAP: usize = 6;

const BOLD: &str = "1";
const DIM: &str = "2";
const RED: &str = "31";
const YELLOW: &str = "33";
const BLUE: &str = "34";
const GREY: &str = "90";

#[derive(Clone, Copy)]
pub struct Colour(bool);

impl Colour {
    /// On in a terminal, unless `NO_COLOR` holds a value.
    pub fn new(is_terminal: bool, no_color: Option<&OsStr>) -> Self {
        Self(is_terminal && no_color.is_none_or(OsStr::is_empty))
    }

    fn paint(self, code: &str, text: &str) -> String {
        if self.0 {
            format!("\x1b[{code}m{text}\x1b[0m")
        } else {
            text.to_string()
        }
    }

    pub fn level(self, level: Level) -> String {
        let code = match level {
            Level::Error => RED,
            Level::Warn => YELLOW,
            Level::Info => BLUE,
        };
        self.paint(code, level.name())
    }
}

pub fn problems_text(report: &Report, problems: &[&Problem], colour: Colour) -> String {
    let mut text = String::new();
    for problem in problems {
        text.push_str(&format!(
            "{}:{}: {}: {}\n",
            plain(&problem.path),
            problem.line,
            colour.level(problem.level),
            plain(&problem.message),
        ));
    }
    if !problems.is_empty() {
        text.push('\n');
    }
    let count = |level| problems.iter().filter(|p| p.level == level).count();
    let errors = count(Level::Error);
    let warnings = count(Level::Warn);
    text.push_str(&format!(
        "{errors} error{}, {warnings} warning{}, {} info. {}\n",
        plural(errors),
        plural(warnings),
        count(Level::Info),
        files(report),
    ));
    text
}

pub fn list_text(report: &Report, found: &[&Found], colour: Colour) -> String {
    let group_of = |one: &Found| Group::of(&one.marker, report.today);
    let rows: Vec<String> = found
        .iter()
        .map(|one| details(&one.marker, report.today))
        .collect();
    let width = rows
        .iter()
        .map(|row| row.chars().count())
        .max()
        .unwrap_or(0)
        + GAP;
    let mut text = String::new();
    let mut last = None;
    for (one, row) in found.iter().zip(&rows) {
        let group = group_of(one);
        if last != Some(group) {
            if last.is_some() {
                text.push('\n');
            }
            last = Some(group);
            let count = found
                .iter()
                .filter(|other| group_of(other) == group)
                .count();
            let code = match group {
                Group::Overdue => RED,
                Group::Ready => YELLOW,
                Group::Unscheduled => GREY,
                Group::Deferred => BLUE,
            };
            let heading = format!("{} ({count})", group.heading());
            text.push_str(&format!("{}\n", colour.paint(code, &heading)));
        }
        let title = match one.marker.title.as_str() {
            "" => "(no title)".to_string(),
            title => plain(title),
        };
        let place = format!("{}:{}", plain(&one.path), one.marker.line);
        text.push_str(&format!(
            "  {}\n    {}\n",
            colour.paint(BOLD, &title),
            colour.paint(DIM, &format!("{row:width$}{place}")),
        ));
        for problem in &one.syntax {
            text.push_str(&format!(
                "    {}: {}\n",
                colour.level(problem.level),
                plain(&problem.message)
            ));
        }
    }
    if !found.is_empty() {
        text.push('\n');
    }
    text.push_str(&format!(
        "{} marker{}. {}\n",
        found.len(),
        plural(found.len()),
        files(report),
    ));
    text
}

// The word, the owner and what the date says today.
fn details(marker: &Marker, today: Date) -> String {
    let timing = match marker.state(today) {
        State::Overdue => marker
            .due
            .map(|due| format!("{} late, due {due}", days(due, today))),
        State::Ready => match marker.due {
            Some(due) if due == today => Some(format!("due today, {due}")),
            Some(due) => Some(format!("due in {}, {due}", days(today, due))),
            None => marker.remind_on.map(|day| format!("ready since {day}")),
        },
        State::Deferred => marker
            .remind_on
            .map(|day| format!("ready in {}, {day}", days(today, day))),
        State::Unscheduled => None,
    };
    [Some(marker.word.clone()), marker.owner.clone(), timing]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("  ")
}

fn days(from: Date, to: Date) -> String {
    let count = (to - from).get_days().unsigned_abs() as usize;
    format!("{count} day{}", plural(count))
}

pub fn json(today: Date, found: &[&Found], problems: &[&Problem]) -> String {
    #[derive(Serialize)]
    struct Json<'a> {
        version: u32,
        today: String,
        markers: Vec<JsonMarker<'a>>,
        problems: &'a [&'a Problem],
    }
    #[derive(Serialize)]
    struct JsonMarker<'a> {
        path: &'a str,
        line: usize,
        end_line: usize,
        marker: &'a str,
        owner: Option<&'a str>,
        defer: Option<String>,
        due: Option<String>,
        title: Option<&'a str>,
        body: Option<&'a str>,
        links: &'a [String],
    }
    fn filled(text: &str) -> Option<&str> {
        (!text.is_empty()).then_some(text)
    }
    let markers = found
        .iter()
        .map(|one| JsonMarker {
            path: &one.path,
            line: one.marker.line,
            end_line: one.marker.end_line,
            marker: &one.marker.word,
            owner: one.marker.owner.as_deref(),
            defer: one.marker.defer.map(|day| day.to_string()),
            due: one.marker.due.map(|day| day.to_string()),
            title: filled(&one.marker.title),
            body: filled(&one.marker.body),
            links: &one.marker.links,
        })
        .collect();
    let json = Json {
        version: 1,
        today: today.to_string(),
        markers,
        problems,
    };
    let mut text = serde_json::to_string_pretty(&json).expect("strings and numbers");
    text.push('\n');
    text
}

pub fn github(report: &Report) -> String {
    let mut overdue = Vec::new();
    let mut ready = Vec::new();
    let mut wrong = Vec::new();
    for one in &report.found {
        let marker = &one.marker;
        let at = code(&format!("{}:{}", one.path, marker.line));
        let owner = marker
            .owner
            .as_deref()
            .map_or(String::new(), |owner| format!(" ({})", code(owner)));
        let title = match marker.title.as_str() {
            "" => String::new(),
            title => format!(": {}", code(&shortened(title))),
        };
        let line = |when: String| format!("- {at} {}{owner}, {when}{title}", marker.word);
        match marker.state(report.today) {
            State::Overdue => {
                let tag = one
                    .github
                    .as_ref()
                    .map_or(String::new(), |login| format!(" @{login}"));
                let due = marker.due.map(|day| day.to_string()).unwrap_or_default();
                overdue.push(line(format!("due {due}")) + &tag);
            }
            State::Ready => {
                let day = marker
                    .remind_on
                    .map(|day| day.to_string())
                    .unwrap_or_default();
                ready.push(line(format!("ready since {day}")));
            }
            State::Deferred | State::Unscheduled => {}
        }
        let listed = |problem: &&Problem| problem.level == Level::Error || problem.bad_date;
        for problem in one.syntax.iter().filter(listed) {
            wrong.push(format!("- {at} {}", code(&shortened(&problem.message))));
        }
    }
    let mut text = String::new();
    let mut left_out = 0;
    for (heading, lines) in [
        ("Overdue", overdue),
        ("Ready", ready),
        ("Syntax errors", wrong),
    ] {
        let mut start = format!("### {heading}\n\n");
        if !text.is_empty() {
            start.insert(0, '\n');
        }
        for line in lines {
            if left_out > 0 || text.len() + start.len() + line.len() > ISSUE_LIMIT {
                left_out += 1;
                continue;
            }
            text.push_str(&std::mem::take(&mut start));
            text.push_str(&line);
            text.push('\n');
        }
    }
    if left_out > 0 {
        text.push_str(&format!("\nNot shown, to fit in one issue: {left_out}.\n"));
    }
    text
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

fn files(report: &Report) -> String {
    let mut text = format!("Files checked: {}.", report.checked);
    if report.unknown > 0 {
        text.push_str(&format!(" Skipped, unknown type: {}.", report.unknown));
    }
    text
}

// Comments may hold terminal escape codes.
fn plain(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

fn shortened(text: &str) -> String {
    match text.char_indices().nth(TITLE_LIMIT) {
        Some((end, _)) => format!("{}...", &text[..end]),
        None => text.to_string(),
    }
}

// In a code span GitHub renders no mention, HTML, link or Markdown.
fn code(text: &str) -> String {
    let text = plain(text);
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    if text.starts_with('`') || text.ends_with('`') {
        format!("{fence} {text} {fence}")
    } else {
        format!("{fence}{text}{fence}")
    }
}

#[cfg(test)]
mod tests;
