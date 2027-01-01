use std::collections::BTreeMap;
use std::ffi::OsStr;

use clap::ValueEnum;
use jiff::civil::Date;
use serde::Serialize;

use crate::config::Level;
use crate::parser::{Marker, State};
use crate::report::{Found, Group, Problem, Report};

// GitHub refuses an issue body over 65536 characters.
const ISSUE_LIMIT: usize = 60_000;
const TITLE_LIMIT: usize = 200;
const BOLD: &str = "1";
const DIM: &str = "2";
const RED: &str = "1;31";
const YELLOW: &str = "1;33";
const BLUE: &str = "1;34";
const GREEN: &str = "1;32";
const MAGENTA: &str = "1;35";
const CYAN: &str = "36";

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
        self.paint(level_code(level), level.name())
    }
}

pub fn problems_text(report: &Report, problems: &[&Problem], colour: Colour) -> String {
    let mut text = String::new();
    for problem in problems {
        let place = format!("{}:{}", plain(&problem.path), problem.line);
        let message = plain(&problem.message);
        // A message starts with its marker word and a colon.
        let message = match message.split_once(':') {
            Some((word, rest)) => format!("{}:{rest}", colour.paint(BOLD, word)),
            None => message,
        };
        text.push_str(&format!(
            "{}: {}: {message}\n",
            colour.paint(BOLD, &place),
            colour.level(problem.level),
        ));
    }
    let total = if problems.is_empty() {
        colour.paint(GREEN, "No problems.")
    } else {
        text.push('\n');
        let count = |level: Level, name: &str| {
            let count = problems.iter().filter(|p| p.level == level).count();
            let ending = match level {
                Level::Info => "",
                _ => plural(count),
            };
            let code = if count > 0 { level_code(level) } else { DIM };
            colour.paint(code, &format!("{count} {name}{ending}"))
        };
        format!(
            "{}, {}, {}.",
            count(Level::Error, "error"),
            count(Level::Warn, "warning"),
            count(Level::Info, "info"),
        )
    };
    text.push_str(&format!("{total} {}\n", colour.paint(DIM, &files(report))));
    text
}

fn level_code(level: Level) -> &'static str {
    match level {
        Level::Error => RED,
        Level::Warn => YELLOW,
        Level::Info => BLUE,
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum GroupBy {
    Status,
    Marker,
    Owner,
    File,
}

impl GroupBy {
    fn key<'a>(self, row: &Row<'a>) -> Key<'a> {
        let one = row.one;
        match self {
            Self::Status => Key::State(row.group),
            Self::Marker => Key::Name(&one.marker.word),
            Self::Owner => one.marker.owner.as_deref().map_or(Key::NoOwner, Key::Name),
            Self::File => Key::Name(&one.path),
        }
    }
}

// The order of the variants is the order the groups stand in.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key<'a> {
    State(Group),
    Name(&'a str),
    NoOwner,
}

impl Key<'_> {
    fn heading(&self, count: usize, colour: Colour) -> String {
        let (code, name) = match *self {
            // Dim does not combine with bold, so this heading is only bold.
            Self::State(group @ Group::Unscheduled) => (BOLD, group.heading().to_string()),
            Self::State(group) => (state_code(group), group.heading().to_string()),
            Self::Name(name) => (BOLD, plain(name)),
            Self::NoOwner => (BOLD, "No owner".to_string()),
        };
        colour.paint(code, &format!("{name} ({count})"))
    }
}

pub fn list_text(
    report: &Report,
    found: &[&Found],
    group_by: Option<GroupBy>,
    colour: Colour,
) -> String {
    let rows: Vec<Row> = found
        .iter()
        .map(|one| Row::new(one, report.today))
        .collect();
    let widths: [usize; 3] = std::array::from_fn(|column| {
        let lengths = rows.iter().map(|row| row.columns[column].chars().count());
        lengths.max().unwrap_or(0)
    });
    let lines = |row: &Row| row.lines(widths, colour);
    let mut text = match group_by {
        None => rows.iter().map(lines).collect::<String>(),
        Some(by) => {
            let mut groups: BTreeMap<Key, Vec<&Row>> = BTreeMap::new();
            for row in &rows {
                groups.entry(by.key(row)).or_default().push(row);
            }
            let blocks: Vec<String> = groups
                .into_iter()
                .map(|(key, rows)| {
                    let heading = key.heading(rows.len(), colour);
                    let body: String = rows.into_iter().map(lines).collect();
                    format!("{heading}\n{body}")
                })
                .collect();
            blocks.join("\n")
        }
    };
    if !rows.is_empty() {
        text.push('\n');
    }
    let total = format!("{} marker{}", rows.len(), plural(rows.len()));
    text.push_str(&colour.paint(BOLD, &total));
    let counts: Vec<String> = [
        Group::Overdue,
        Group::Ready,
        Group::Deferred,
        Group::Unscheduled,
    ]
    .into_iter()
    .filter_map(|group| {
        let count = rows.iter().filter(|row| row.group == group).count();
        let words = format!("{count} {}", group.heading().to_lowercase());
        (count > 0).then(|| colour.paint(state_code(group), &words))
    })
    .collect();
    if !counts.is_empty() {
        text.push_str(&format!(": {}", counts.join(", ")));
    }
    text.push_str(&format!(". {}\n", colour.paint(DIM, &files(report))));
    text
}

struct Row<'a> {
    one: &'a Found,
    group: Group,
    columns: [String; 3],
}

impl<'a> Row<'a> {
    fn new(one: &'a Found, today: Date) -> Self {
        Self {
            one,
            group: Group::of(&one.marker, today),
            columns: [
                format!("{}:{}", plain(&one.path), one.marker.line),
                timing(&one.marker, today),
                one.marker.word.clone(),
            ],
        }
    }

    fn lines(&self, widths: [usize; 3], colour: Colour) -> String {
        let codes = [BOLD, state_code(self.group), MAGENTA];
        let mut text = String::new();
        for ((column, width), code) in self.columns.iter().zip(widths).zip(codes) {
            text.push_str(&colour.paint(code, &format!("{column:width$}")));
            text.push_str("  ");
        }
        match self.one.marker.title.as_str() {
            "" => text.push_str("(no title)"),
            title => text.push_str(&plain(title)),
        }
        if let Some(owner) = &self.one.marker.owner {
            text.push_str(&format!("  {}", colour.paint(CYAN, owner)));
        }
        text.push('\n');
        for problem in &self.one.syntax {
            text.push_str(&format!(
                "  {}: {}\n",
                colour.level(problem.level),
                plain(&problem.message)
            ));
        }
        text
    }
}

fn state_code(group: Group) -> &'static str {
    match group {
        Group::Overdue => RED,
        Group::Ready => YELLOW,
        Group::Deferred => BLUE,
        Group::Unscheduled => DIM,
    }
}

fn timing(marker: &Marker, today: Date) -> String {
    let timing = match marker.state(today) {
        State::Overdue => marker.due.map(|due| format!("{} late", days(due, today))),
        State::Ready => match marker.due {
            Some(due) if due == today => Some("due today".to_string()),
            Some(due) => Some(format!("{} left", days(today, due))),
            None => marker.remind_on.map(|day| match day == today {
                true => "ready today".to_string(),
                false => format!("ready for {}", days(day, today)),
            }),
        },
        State::Deferred => marker
            .remind_on
            .map(|day| format!("in {}", days(today, day))),
        State::Unscheduled => None,
    };
    timing.unwrap_or_else(|| "unscheduled".to_string())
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
