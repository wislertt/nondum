use std::collections::BTreeMap;
use std::ffi::OsStr;

use clap::ValueEnum;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::config::Level;
use crate::parser::{Marker, State};
use crate::report::{Found, Group, Problem, Report};

// GitHub refuses an issue body over 65536 characters.
const ISSUE_LIMIT: usize = 60_000;
const TITLE_LIMIT: usize = 200;
const WIDEST: usize = 100;
const BOLD: &str = "1";
const DIM: &str = "2";
const RED: &str = "31";
const YELLOW: &str = "33";
const BOLD_RED: &str = "1;31";
const GREEN: &str = "1;32";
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

    /// The start of a message on stderr, as clap paints it.
    pub fn error_label(self) -> String {
        self.paint(BOLD_RED, "error")
    }
}

fn level_code(level: Level) -> &'static str {
    match level {
        Level::Error => RED,
        Level::Warn => YELLOW,
        Level::Info => DIM,
    }
}

#[derive(Clone, Copy, PartialEq, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum GroupBy {
    Status,
    Marker,
    Owner,
    File,
    Project,
}

impl GroupBy {
    fn key<'a>(self, row: &Row<'a>, words: &[String]) -> Key<'a> {
        let one = row.one;
        match self {
            Self::Status => Key::State(row.group),
            Self::Marker => {
                let word = one.marker.word.as_str();
                let place = words.iter().position(|one| one == word);
                Key::Word(place.unwrap_or(words.len()), word)
            }
            Self::Owner => one
                .marker
                .owner
                .as_deref()
                .map_or(Key::Missing("No owner"), Key::Name),
            Self::File => Key::Name(&one.path),
            Self::Project => one
                .project
                .as_deref()
                .map_or(Key::Missing("No project"), Key::Name),
        }
    }
}

// The order of the variants is the order the groups stand in.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Key<'a> {
    State(Group),
    Word(usize, &'a str),
    Name(&'a str),
    Missing(&'static str),
}

impl Key<'_> {
    fn name(&self, rows: &[&Row], colour: Colour) -> String {
        match *self {
            Self::State(group) => {
                let code = state_code(group, rows.iter().copied());
                colour.paint(code, group.heading())
            }
            Self::Word(_, name) | Self::Name(name) => colour.paint(BOLD, &plain(name)),
            Self::Missing(name) => colour.paint(BOLD, name),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Look {
    List,
    /// Each marker with its level, then the verdict.
    Check,
    /// As `Check`, for the syntax alone.
    Lint,
}

pub struct Layout {
    pub look: Look,
    pub group_by: Vec<GroupBy>,
    pub body: bool,
    pub width: usize,
    pub cut: bool,
}

impl Layout {
    fn width(&self) -> usize {
        self.width.min(WIDEST)
    }

    fn fit(&self, text: String, room: usize) -> String {
        if !self.cut || text.chars().count() <= room {
            return text;
        }
        let kept: String = text.chars().take(room.saturating_sub(1)).collect();
        format!("{}…", kept.trim_end())
    }
}

pub fn list_text(report: &Report, found: &[&Found], layout: &Layout, colour: Colour) -> String {
    let rows: Vec<Row> = found
        .iter()
        .map(|one| Row::new(one, report.today, layout.look))
        .collect();
    let markers = |rows: &[&Row]| {
        let markers: Vec<String> = rows.iter().map(|row| row.lines(layout, colour)).collect();
        markers.join("\n")
    };
    let mut text = if layout.group_by.is_empty() {
        markers(&rows.iter().collect::<Vec<_>>())
    } else {
        let words = report.configs.first().map_or(&[][..], |one| &one.words);
        let mut groups: BTreeMap<Vec<Key>, Vec<&Row>> = BTreeMap::new();
        for row in &rows {
            let keys = layout.group_by.iter().map(|by| by.key(row, words));
            groups.entry(keys.collect()).or_default().push(row);
        }
        let blocks: Vec<String> = groups
            .into_iter()
            .map(|(keys, rows)| {
                let names: Vec<String> = keys.iter().map(|key| key.name(&rows, colour)).collect();
                format!(
                    "{} {}\n\n{}",
                    names.join(&colour.paint(DIM, " · ")),
                    colour.paint(DIM, &rows.len().to_string()),
                    markers(&rows)
                )
            })
            .collect();
        blocks.join("\n\n")
    };
    if !rows.is_empty() {
        text.push('\n');
    }
    if layout.look == Look::Lint {
        text.push_str(&format!(
            "{} {}\n",
            verdict(&rows, colour),
            colour.paint(DIM, &files(report))
        ));
        return text;
    }
    if layout.look == Look::Check {
        text.push_str(&format!(
            "{}. {}\n",
            check_counts(&rows, colour),
            colour.paint(DIM, &files(report))
        ));
        return text;
    }
    let total = format!("{} marker{}", rows.len(), plural(rows.len()));
    text.push_str(&colour.paint(BOLD, &total));
    let counts: Vec<String> = Group::ALL
        .into_iter()
        .filter_map(|group| {
            let of_group = rows.iter().filter(|row| row.group == group);
            let count = of_group.clone().count();
            let mut words = format!("{count} {}", group.heading().to_lowercase());
            if group == Group::SyntaxError {
                words.push_str(plural(count));
            }
            (count > 0).then(|| colour.paint(state_code(group, of_group), &words))
        })
        .collect();
    if !counts.is_empty() {
        text.push_str(&format!(": {}", counts.join(", ")));
    }
    text.push_str(&format!(". {}\n", colour.paint(DIM, &files(report))));
    if rows.iter().any(|row| row.group == Group::SyntaxError) {
        text.push_str(&format!(
            "{} {}\n",
            colour.paint(DIM, "What is wrong with the syntax:"),
            colour.paint(CYAN, "nondum lint"),
        ));
    }
    text
}

pub fn hidden_line(view: &str, typed: bool, hidden: usize, colour: Colour) -> String {
    let view = plain(view);
    let them = if hidden == 1 { "it" } else { "them" };
    let replace = if typed {
        format!(", replace --view {view} with")
    } else {
        String::new()
    };
    let text = format!(
        "Hidden by the view {view}: {hidden} marker{}. To show {them}{replace}:",
        plural(hidden)
    );
    format!(
        "{} {}\n",
        colour.paint(DIM, &text),
        colour.paint(CYAN, "--no-view")
    )
}

// A marker counts once, at its highest level.
fn verdict(rows: &[Row], colour: Colour) -> String {
    if rows.iter().all(|row| row.level.is_none()) {
        return colour.paint(GREEN, "No problems.");
    }
    let counts = [Level::Error, Level::Warn, Level::Info].map(|level| {
        let count = rows.iter().filter(|row| row.level == Some(level)).count();
        let code = if count > 0 { level_code(level) } else { DIM };
        colour.paint(code, &level_count(level, count))
    });
    format!("{}.", counts.join(", "))
}

fn level_count(level: Level, count: usize) -> String {
    match level {
        Level::Error => format!("{count} error{}", plural(count)),
        Level::Warn => format!("{count} warning{}", plural(count)),
        Level::Info => format!("{count} info"),
    }
}

fn check_counts(rows: &[Row], colour: Colour) -> String {
    let mut parts = Vec::new();
    for level in [Level::Error, Level::Warn, Level::Info] {
        let states: Vec<(usize, String)> = Group::ALL
            .into_iter()
            .map(|group| {
                let here = |row: &&Row| row.level == Some(level) && row.group == group;
                let name = match group {
                    Group::SyntaxError => "syntax".to_string(),
                    _ => group.heading().to_lowercase(),
                };
                (rows.iter().filter(here).count(), name)
            })
            .filter(|(count, _)| *count > 0)
            .collect();
        let inside = match states.as_slice() {
            [] => continue,
            [(_, name)] => name.clone(),
            several => several
                .iter()
                .map(|(count, name)| format!("{count} {name}"))
                .collect::<Vec<_>>()
                .join(", "),
        };
        let count = states.iter().map(|(count, _)| count).sum();
        let part = format!("{} ({inside})", level_count(level, count));
        parts.push(colour.paint(level_code(level), &part));
    }
    if parts.is_empty() {
        parts.push(colour.paint(GREEN, "No problems"));
    }
    let deferred = rows.iter().filter(|row| row.level.is_none()).count();
    if deferred > 0 {
        parts.push(colour.paint(DIM, &format!("{deferred} deferred")));
    }
    parts.join(", ")
}

struct Row<'a> {
    one: &'a Found,
    group: Group,
    timing: String,
    /// The highest level of what is checked; `None` in a plain list.
    level: Option<Level>,
    /// What is wrong with the syntax, without the marker word.
    messages: Vec<String>,
}

impl<'a> Row<'a> {
    fn new(one: &'a Found, today: Date, look: Look) -> Self {
        let group = Group::of(one, today);
        let timing = match group {
            Group::SyntaxError => "syntax error".to_string(),
            _ => timing(&one.marker, today),
        };
        let syntax = worst(&one.syntax);
        let date = one.date.as_ref().filter(|_| look == Look::Check);
        let level = match look {
            Look::List => None,
            Look::Check | Look::Lint => syntax.max(date.map(|problem| problem.level)),
        };
        let mut messages = Vec::new();
        if look != Look::List && syntax.is_some() {
            let prefix = format!("{}: ", one.marker.word);
            let short = |problem: &'a Problem| {
                let message = problem.message.as_str();
                message.strip_prefix(&prefix).unwrap_or(message)
            };
            messages.extend(one.syntax.iter().map(|problem| plain(short(problem))));
            let came = matches!(one.marker.state(today), State::Overdue | State::Ready);
            let raises_level = |problem: &&Problem| Some(problem.level) > syntax;
            if let Some(date) = date.filter(|problem| came || raises_level(problem)) {
                let title = format!(": {}", one.marker.title);
                let what = short(date);
                messages.push(plain(what.strip_suffix(&title).unwrap_or(what)));
            }
        }
        Self {
            one,
            group,
            timing,
            level,
            messages,
        }
    }

    fn lines(&self, layout: &Layout, colour: Colour) -> String {
        let marker = &self.one.marker;
        let later = self.group == Group::Deferred;
        let state = state_code(self.group, [self]);
        let width = layout.width();

        let mark = if later { "○" } else { "●" };
        // The level has a column of its own, as wide as `error` and two spaces.
        let (level, level_width) = match (layout.look, self.level) {
            (Look::List, _) => (String::new(), 0),
            (_, Some(level)) => {
                let space = " ".repeat(7 - level.name().len());
                (format!("{}{space}", colour.paint(state, level.name())), 7)
            }
            (_, None) => (" ".repeat(7), 7),
        };
        let indent = " ".repeat(2 + level_width);
        // The heading has the word already.
        let (word, word_width) = if layout.group_by.contains(&GroupBy::Marker) {
            (String::new(), 0)
        } else {
            let word = plain(&marker.word);
            (colour.paint(DIM, &word) + "  ", word.chars().count() + 2)
        };
        let title = match marker.title.as_str() {
            "" => "(no title)".to_string(),
            title => plain(title),
        };
        let before = 2 + level_width + word_width;
        let after = self.timing.chars().count();
        let title = layout.fit(title, width.saturating_sub(before + 2 + after));
        let space = width
            .saturating_sub(before + title.chars().count() + after)
            .max(2);
        let mut text = format!(
            "{} {level}{word}{}{}{}\n",
            colour.paint(state, mark),
            colour.paint(if later { DIM } else { BOLD }, &title),
            " ".repeat(space),
            colour.paint(state, &self.timing),
        );

        if layout.body {
            for line in marker.body.lines() {
                let line = layout.fit(plain(line), width.saturating_sub(indent.len()));
                let line = if later {
                    colour.paint(DIM, &line)
                } else {
                    line
                };
                text.push_str(&format!("{indent}{line}\n"));
            }
        }
        // Never cut: this is what has to be read.
        for message in &self.messages {
            text.push_str(&format!("{indent}{message}\n"));
        }

        text.push_str(&indent);
        if let Some(owner) = &marker.owner {
            text.push_str(&colour.paint(DIM, &plain(owner)));
            text.push_str(&colour.paint(DIM, " · "));
        }
        let place = format!("{}:{}", plain(&self.one.path), marker.line);
        text.push_str(&colour.paint(DIM, &place));
        text.push('\n');
        text
    }
}

fn worst(problems: &[Problem]) -> Option<Level> {
    problems.iter().map(|problem| problem.level).max()
}

fn state_code<'a>(group: Group, rows: impl IntoIterator<Item = &'a Row<'a>>) -> &'static str {
    if group == Group::Deferred {
        return DIM;
    }
    let level = rows
        .into_iter()
        .filter_map(|row| match (row.level, group) {
            (None, Group::SyntaxError) => worst(&row.one.syntax),
            (level, _) => level,
        })
        .max();
    level.map_or(
        match group {
            Group::Ready => YELLOW,
            Group::Unscheduled => DIM,
            _ => RED,
        },
        level_code,
    )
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

pub fn github(today: Date, found: &[&Found]) -> String {
    let mut overdue = Vec::new();
    let mut ready = Vec::new();
    let mut wrong = Vec::new();
    for one in found {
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
        match marker.state(today) {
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
