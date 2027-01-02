use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use clap::ValueEnum;
use jiff::civil::Date;
use serde::{Deserialize, Serialize};

use crate::config::{
    Config, DEFAULT_OVERDUE, DEFAULT_READY, DEFAULT_SYNTAX, DEFAULT_UNSCHEDULED, Field, Level,
    Levels,
};
use crate::files::{self, Collected};
use crate::parser::{self, Marker, State, SyntaxError};
use crate::scanner::{Language, language_for, language_for_script, scan};

pub struct Found {
    /// From the current folder, with `/`.
    pub path: String,
    pub marker: Marker,
    /// The path of its project, as `--group-by project` shows it.
    pub project: Option<String>,
    /// The owner's GitHub login, when the config lists it.
    pub github: Option<String>,
    /// The wrong syntax, forbidden words and missing fields.
    pub syntax: Vec<Problem>,
    /// What the date says today.
    pub date: Option<Problem>,
}

/// In the order to list them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, ValueEnum)]
#[serde(rename_all = "kebab-case")]
pub enum Group {
    SyntaxError,
    Overdue,
    Ready,
    Unscheduled,
    Deferred,
}

impl Group {
    pub const ALL: [Self; 5] = [
        Self::SyntaxError,
        Self::Overdue,
        Self::Ready,
        Self::Unscheduled,
        Self::Deferred,
    ];

    pub fn of(one: &Found, today: Date) -> Self {
        if one.syntax.is_empty() {
            Self::by_date(&one.marker, today)
        } else {
            Self::SyntaxError
        }
    }

    pub fn by_date(marker: &Marker, today: Date) -> Self {
        match marker.state(today) {
            State::Overdue => Self::Overdue,
            State::Ready => Self::Ready,
            State::Unscheduled => Self::Unscheduled,
            State::Deferred => Self::Deferred,
        }
    }

    pub fn heading(self) -> &'static str {
        match self {
            Self::SyntaxError => "Syntax error",
            Self::Overdue => "Overdue",
            Self::Ready => "Ready",
            Self::Unscheduled => "Unscheduled",
            Self::Deferred => "Deferred",
        }
    }
}

#[derive(Clone, Serialize)]
pub struct Problem {
    pub path: String,
    pub line: usize,
    pub level: Level,
    pub message: String,
    /// A mistyped date never comes, so the issue names it at any level.
    #[serde(skip)]
    pub bad_date: bool,
}

pub struct Report {
    pub today: Date,
    /// In order of path and line.
    pub found: Vec<Found>,
    /// Each `nondum.toml` of the run, in the order of the paths.
    pub configs: Vec<Arc<Config>>,
    pub checked: usize,
    pub unknown: usize,
}

pub fn read(paths: &[PathBuf], today: Date, flags: Levels) -> Result<Report, String> {
    let here = std::env::current_dir()
        .and_then(fs::canonicalize)
        .map_err(|error| format!("current folder: {error}"))?;
    let Collected { files, configs } = files::collect(paths)?;
    let mut report = Report {
        today,
        found: Vec::new(),
        configs,
        checked: 0,
        unknown: 0,
    };
    for (path, config) in files {
        let shown = relative(&path, &here);
        let fail = |error: std::io::Error| format!("{shown}: {error}");
        let Some(language) = language(&path, &config).map_err(fail)? else {
            report.unknown += 1;
            continue;
        };
        let source = fs::read(&path).map_err(fail)?;
        report.checked += 1;
        let project = config.project(&path).map(|(folder, inside)| {
            // Two repos may have projects of one name.
            if report.configs.len() > 1 {
                relative(&folder, &here)
            } else {
                joined(&inside)
            }
        });
        for marker in parser::parse(&scan(&language, &source), &config.rules) {
            let mut found = judge(&shown, marker, &config, today, flags);
            found.project.clone_from(&project);
            report.found.push(found);
        }
    }
    report
        .found
        .sort_by(|a, b| (&a.path, a.marker.line).cmp(&(&b.path, b.marker.line)));
    Ok(report)
}

fn language(path: &Path, config: &Config) -> std::io::Result<Option<Language>> {
    if let Some(language) = language_for(path, &config.languages) {
        return Ok(Some(language.clone()));
    }
    if path.extension().is_some() {
        return Ok(None);
    }
    let mut start = Vec::new();
    File::open(path)?.take(256).read_to_end(&mut start)?;
    Ok(language_for_script(&start).cloned())
}

fn relative(path: &Path, here: &Path) -> String {
    let path_parts: Vec<Component> = path.components().collect();
    let here_parts: Vec<Component> = here.components().collect();
    let shared = path_parts
        .iter()
        .zip(&here_parts)
        .take_while(|(a, b)| a == b)
        .count();
    // On Windows another drive shares nothing, so the path stays whole.
    if shared == 0 {
        return path.to_string_lossy().replace('\\', "/");
    }
    if shared == path_parts.len() && shared == here_parts.len() {
        return ".".to_string();
    }
    let up = std::iter::repeat_n(Component::ParentDir, here_parts.len() - shared);
    let down = path_parts[shared..].iter().copied();
    joined(&up.chain(down).collect::<PathBuf>())
}

fn joined(path: &Path) -> String {
    let parts: Vec<_> = path
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect();
    parts.join("/")
}

fn judge(path: &str, marker: Marker, config: &Config, today: Date, flags: Levels) -> Found {
    let levels = config.levels_of(&marker.word, flags);
    let problem = |level: Level, message: String, bad_date: bool| Problem {
        path: path.to_string(),
        line: marker.line,
        level,
        message,
        bad_date,
    };
    let word = &marker.word;
    let forbidden = config.rules.get(word).is_some_and(|rule| rule.forbidden);
    let is_bad_date = |error: &SyntaxError| matches!(error, SyntaxError::BadDate(_));
    // A forbidden word has to go, so its syntax and fields are not judged.
    let messages = if forbidden {
        let bad_date = marker.errors.iter().any(is_bad_date);
        vec![(format!("{word}: forbidden word"), bad_date)]
    } else {
        let wrong = marker
            .errors
            .iter()
            .map(|error| (error.to_string(), is_bad_date(error)));
        let required = config.require.get(word).into_iter().flatten();
        let missing = required.filter_map(|field| match field {
            Field::Owner => marker.owner.is_none().then_some("an owner"),
            Field::Defer => marker.defer.is_none().then_some("a defer date"),
            Field::Due => marker.due.is_none().then_some("a due date"),
            Field::Link => marker.links.is_empty().then_some("a link"),
        });
        wrong
            .chain(missing.map(|what| (format!("{what} is required"), false)))
            .map(|(message, bad_date)| (format!("{word}: {message}"), bad_date))
            .collect()
    };
    let syntax_level = levels.syntax.unwrap_or(DEFAULT_SYNTAX);
    let syntax = messages
        .into_iter()
        .map(|(message, bad_date)| problem(syntax_level, message, bad_date))
        .collect();
    let title = match marker.title.as_str() {
        "" => String::new(),
        title => format!(": {title}"),
    };
    let date = match marker.state(today) {
        State::Deferred => None,
        State::Unscheduled => Some((
            levels.unscheduled.unwrap_or(DEFAULT_UNSCHEDULED),
            "unscheduled".to_string(),
        )),
        State::Ready => marker.remind_on.map(|day| {
            let level = levels.ready.unwrap_or(DEFAULT_READY);
            (level, format!("ready since {day}"))
        }),
        State::Overdue => marker.due.map(|due| {
            let level = levels.overdue.unwrap_or(DEFAULT_OVERDUE);
            (level, format!("overdue, due {due}"))
        }),
    }
    .map(|(level, what)| problem(level, format!("{word}: {what}{title}"), false));
    let github = marker
        .owner
        .as_ref()
        .and_then(|owner| config.github.get(owner))
        .cloned();
    Found {
        path: path.to_string(),
        marker,
        project: None,
        github,
        syntax,
        date,
    }
}
