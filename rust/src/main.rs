use std::io::{ErrorKind, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use jiff::ZonedDateTime;
use jiff::civil::Date;

mod config;
mod files;
mod output;
mod parser;
mod report;
mod scanner;

use config::{DEFAULT_FORM, DEFAULT_NO_DATE, DEFAULT_OVERDUE, DEFAULT_PASSED, Level, Levels};
use report::{Found, Group, Problem, Report};

/// Check and list TODO-style comment markers, with owners and dates.
#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Check the form: wrong forms, forbidden words and missing fields.
    Lint {
        #[command(flatten)]
        common: Common,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Check the dates, and the form.
    Check {
        #[command(flatten)]
        common: Common,
        #[arg(long, value_enum, default_value_t = CheckFormat::Text)]
        format: CheckFormat,
        #[arg(long, value_enum, help = level_help("a marker without a date", DEFAULT_NO_DATE))]
        no_date: Option<Level>,
        #[arg(long, value_enum, help = level_help("a passed defer date", DEFAULT_PASSED))]
        passed: Option<Level>,
        #[arg(long, value_enum, help = level_help("a passed due date", DEFAULT_OVERDUE))]
        overdue: Option<Level>,
    },
    /// List every marker: passed dates first, then by date, then those without one.
    List {
        #[command(flatten)]
        common: Common,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
        /// Only this marker word; may be given more than once.
        #[arg(long)]
        marker: Vec<String>,
        /// Only this owner; may be given more than once.
        #[arg(long)]
        owner: Vec<String>,
        /// Only markers whose date has passed.
        #[arg(long)]
        due: bool,
    },
}

#[derive(Args)]
struct Common {
    /// Files and folders [default: the current folder]
    paths: Vec<PathBuf>,
    /// Take this as today, as YYYY-MM-DD.
    #[arg(long, value_parser = date)]
    today: Option<Date>,
    #[arg(
        long,
        value_enum,
        help = level_help("a wrong form, forbidden word or missing field", DEFAULT_FORM)
    )]
    form: Option<Level>,
}

#[derive(Clone, Copy, ValueEnum)]
enum Format {
    Text,
    Json,
}

#[derive(Clone, Copy, ValueEnum)]
enum CheckFormat {
    Text,
    Json,
    /// The text of a GitHub issue; empty when there is nothing to remind of.
    Github,
}

fn level_help(what: &str, default: Level) -> String {
    format!("Level of {what} [default: {}]", default.name())
}

fn date(text: &str) -> Result<Date, String> {
    parser::parse_date(text).ok_or_else(|| "not a date (YYYY-MM-DD)".to_string())
}

fn main() -> ExitCode {
    // clap exits 2 on a wrong command line, which is "could not run" here too.
    let Some(command) = Cli::parse().command else {
        return match Cli::command().print_help() {
            Ok(()) => ExitCode::SUCCESS,
            Err(_) => ExitCode::from(2),
        };
    };
    let (output, code) = match run(command) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
    };
    let mut stdout = std::io::stdout().lock();
    match stdout
        .write_all(output.as_bytes())
        .and_then(|()| stdout.flush())
    {
        // A reader such as `head` may close the pipe early.
        Err(error) if error.kind() != ErrorKind::BrokenPipe => {
            eprintln!("error: {error}");
            ExitCode::from(2)
        }
        _ => code,
    }
}

fn read(common: &Common, flags: Levels) -> Result<Report, String> {
    let today = common.today.unwrap_or_else(|| ZonedDateTime::now().date());
    let here = [PathBuf::from(".")];
    let paths = if common.paths.is_empty() {
        &here
    } else {
        common.paths.as_slice()
    };
    let flags = Levels {
        form: common.form,
        ..flags
    };
    report::read(paths, today, flags)
}

fn run(command: Command) -> Result<(String, ExitCode), String> {
    match command {
        Command::Lint { common, format } => {
            let report = read(&common, Levels::default())?;
            let found: Vec<&Found> = report.found.iter().collect();
            let problems: Vec<&Problem> = found.iter().flat_map(|one| &one.form).collect();
            let output = match format {
                Format::Text => output::problems_text(&report, &problems),
                Format::Json => output::json(report.today, &found, &problems),
            };
            Ok((output, code(&problems)))
        }
        Command::Check {
            common,
            format,
            no_date,
            passed,
            overdue,
        } => {
            let flags = Levels {
                no_date,
                passed,
                overdue,
                form: None,
            };
            let report = read(&common, flags)?;
            let found: Vec<&Found> = report.found.iter().collect();
            let problems: Vec<&Problem> = found
                .iter()
                .flat_map(|one| one.form.iter().chain(&one.date))
                .collect();
            let output = match format {
                CheckFormat::Text => output::problems_text(&report, &problems),
                CheckFormat::Json => output::json(report.today, &found, &problems),
                CheckFormat::Github => output::github(&report),
            };
            Ok((output, code(&problems)))
        }
        Command::List {
            common,
            format,
            marker,
            owner,
            due,
        } => {
            let report = read(&common, Levels::default())?;
            let mut found: Vec<&Found> = report
                .found
                .iter()
                .filter(|one| marker.is_empty() || marker.contains(&one.marker.word))
                .filter(|one| {
                    owner.is_empty()
                        || one
                            .marker
                            .owner
                            .as_ref()
                            .is_some_and(|name| owner.contains(name))
                })
                .filter(|one| !due || Group::of(&one.marker, report.today) == Group::Passed)
                .collect();
            // Stable, so markers of one day stay in order of path and line.
            found.sort_by_key(|one| {
                let group = Group::of(&one.marker, report.today);
                (group, one.marker.remind_on)
            });
            let output = match format {
                Format::Text => output::list_text(&report, &found),
                Format::Json => {
                    let problems: Vec<&Problem> = found.iter().flat_map(|one| &one.form).collect();
                    output::json(report.today, &found, &problems)
                }
            };
            Ok((output, ExitCode::SUCCESS))
        }
    }
}

fn code(problems: &[&Problem]) -> ExitCode {
    if problems.iter().any(|problem| problem.level == Level::Error) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
