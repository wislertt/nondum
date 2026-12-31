use jiff::civil::Date;
use serde::Serialize;

use crate::config::Level;
use crate::parser::State;
use crate::report::{Found, Group, Problem, Report};

// GitHub refuses an issue body over 65536 characters.
const ISSUE_LIMIT: usize = 60_000;
const TITLE_LIMIT: usize = 200;

pub fn problems_text(report: &Report, problems: &[&Problem]) -> String {
    let mut text = String::new();
    for problem in problems {
        text.push_str(&format!(
            "{}:{}: {}: {}\n",
            plain(&problem.path),
            problem.line,
            problem.level.name(),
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

pub fn list_text(report: &Report, found: &[&Found]) -> String {
    let mut text = String::new();
    let mut last = None;
    for one in found {
        let marker = &one.marker;
        let group = Group::of(marker, report.today);
        if last != Some(group) {
            if last.is_some() {
                text.push('\n');
            }
            last = Some(group);
            text.push_str(&format!("{}:\n", group.heading()));
        }
        let fields: Vec<String> = [
            marker.owner.clone(),
            marker.defer.map(|day| day.to_string()),
            marker.due.map(|day| format!("due={day}")),
        ]
        .into_iter()
        .flatten()
        .collect();
        let fields = if fields.is_empty() {
            String::new()
        } else {
            format!("({})", fields.join(", "))
        };
        let overdue = if marker.state(report.today) == State::Overdue {
            " [overdue]"
        } else {
            ""
        };
        text.push_str(&format!(
            "  {}:{}: {}{fields}: {}{overdue}\n",
            plain(&one.path),
            marker.line,
            marker.word,
            plain(&marker.title),
        ));
        for problem in &one.form {
            text.push_str(&format!(
                "    {}: {}\n",
                problem.level.name(),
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
    let mut passed = Vec::new();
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
            State::Passed => {
                let day = marker
                    .remind_on
                    .map(|day| day.to_string())
                    .unwrap_or_default();
                passed.push(line(format!("passed on {day}")));
            }
            State::Waiting | State::NoDate => {}
        }
        let listed = |problem: &&Problem| problem.level == Level::Error || problem.bad_date;
        for problem in one.form.iter().filter(listed) {
            wrong.push(format!("- {at} {}", code(&shortened(&problem.message))));
        }
    }
    let mut text = String::new();
    let mut left_out = 0;
    for (heading, lines) in [
        ("Overdue", overdue),
        ("Passed", passed),
        ("Wrong form", wrong),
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
