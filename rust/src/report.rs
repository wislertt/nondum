//! The markers of the named paths, and what is wrong with each.

use std::fs::{self, File};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

use jiff::civil::Date;
use serde::Serialize;

use crate::config::{Config, Field, Level, Levels};
use crate::files;
use crate::parser::{self, Marker, State};
use crate::scanner::{Language, language_for, language_for_script, scan};

pub struct Found {
    /// From the current folder, with `/`.
    pub path: String,
    pub marker: Marker,
    /// The owner's GitHub login, when the config lists it.
    pub github: Option<String>,
    /// The wrong form, forbidden words and missing fields.
    pub form: Vec<Problem>,
    /// What the date says today.
    pub date: Option<Problem>,
}

#[derive(Clone, Serialize)]
pub struct Problem {
    pub path: String,
    pub line: usize,
    pub level: Level,
    pub message: String,
}

pub struct Report {
    pub today: Date,
    /// In order of path and line.
    pub found: Vec<Found>,
    pub checked: usize,
    pub unknown: usize,
}

/// `flags` win over the levels of the config.
pub fn read(paths: &[PathBuf], today: Date, flags: Levels) -> Result<Report, String> {
    let here = std::env::current_dir()
        .and_then(fs::canonicalize)
        .map_err(|error| format!("current folder: {error}"))?;
    let mut report = Report {
        today,
        found: Vec::new(),
        checked: 0,
        unknown: 0,
    };
    for (path, config) in files::collect(paths)? {
        let shown = relative(&path, &here);
        let fail = |error: std::io::Error| format!("{shown}: {error}");
        let Some(language) = language(&path, &config).map_err(fail)? else {
            report.unknown += 1;
            continue;
        };
        let source = fs::read(&path).map_err(fail)?;
        report.checked += 1;
        for marker in parser::parse(&scan(&language, &source), &config.rules) {
            report
                .found
                .push(judge(&shown, marker, &config, today, flags));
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
    let up = std::iter::repeat_n("..".into(), here_parts.len() - shared);
    let down = path_parts[shared..]
        .iter()
        .map(|part| part.as_os_str().to_string_lossy());
    up.chain(down).collect::<Vec<_>>().join("/")
}

fn judge(path: &str, marker: Marker, config: &Config, today: Date, flags: Levels) -> Found {
    let levels = config.levels;
    let problem = |level: Level, message: String| Problem {
        path: path.to_string(),
        line: marker.line,
        level,
        message,
    };
    let word = &marker.word;
    let forbidden = config.forbidden.contains(word);
    // A forbidden word has to go, so its form and fields are not judged.
    let messages = if forbidden {
        vec![format!("{word}: forbidden word")]
    } else {
        let wrong = marker.errors.iter().map(ToString::to_string);
        let required = config.require.get(word).into_iter().flatten();
        let missing = required.filter_map(|field| match field {
            Field::Owner => marker.owner.is_none().then_some("an owner"),
            Field::Defer => marker.defer.is_none().then_some("a defer date"),
            Field::Due => marker.due.is_none().then_some("a due date"),
            Field::Link => marker.links.is_empty().then_some("a link"),
        });
        wrong
            .chain(missing.map(|what| format!("{what} is required")))
            .map(|message| format!("{word}: {message}"))
            .collect()
    };
    let form_level = flags.form.or(levels.form).unwrap_or(Level::Error);
    let form = messages
        .into_iter()
        .map(|message| problem(form_level, message))
        .collect();
    let title = match marker.title.as_str() {
        "" => String::new(),
        title => format!(": {title}"),
    };
    let date = match marker.state(today) {
        State::Waiting => None,
        State::NoDate => Some((
            flags.no_date.or(levels.no_date).unwrap_or(Level::Info),
            "no date".to_string(),
        )),
        State::Passed => marker.remind_on.map(|day| {
            let level = flags.passed.or(levels.passed).unwrap_or(Level::Warn);
            (level, format!("passed on {day}"))
        }),
        State::Overdue => marker.due.map(|due| {
            let level = flags.overdue.or(levels.overdue).unwrap_or(Level::Error);
            (level, format!("overdue, due {due}"))
        }),
    }
    .map(|(level, what)| problem(level, format!("{word}: {what}{title}")));
    let github = marker
        .owner
        .as_ref()
        .and_then(|owner| config.github.get(owner))
        .cloned();
    Found {
        path: path.to_string(),
        marker,
        github,
        form,
        date,
    }
}
