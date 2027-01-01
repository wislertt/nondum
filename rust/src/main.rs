use std::io::{ErrorKind, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::builder::styling::{AnsiColor, Styles};
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use jiff::ZonedDateTime;
use jiff::civil::Date;
use terminal_size::{Width, terminal_size_of};

mod config;
mod files;
mod output;
mod parser;
mod report;
mod scanner;

use config::{DEFAULT_OVERDUE, DEFAULT_READY, DEFAULT_SYNTAX, DEFAULT_UNSCHEDULED, Level, Levels};
use output::{Colour, GroupBy, View};
use report::{Found, Group, Problem, Report};

const DEFAULT_WIDTH: usize = 80;

// The colours uv gives its help.
const HELP_STYLES: Styles = Styles::styled()
    .header(AnsiColor::Green.on_default().bold())
    .usage(AnsiColor::Green.on_default().bold())
    .literal(AnsiColor::Cyan.on_default().bold())
    .placeholder(AnsiColor::Cyan.on_default());

/// Check and list TODO-style comment markers, with owners and dates.
#[derive(Parser)]
#[command(version, about, styles = HELP_STYLES)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Check the syntax, forbidden words and missing fields.
    Lint {
        #[command(flatten)]
        common: Common,
        #[arg(long, value_enum, default_value_t = Format::Text)]
        format: Format,
    },
    /// Check the dates, and the syntax.
    Check {
        #[command(flatten)]
        common: Common,
        #[arg(long, value_enum, default_value_t = CheckFormat::Text)]
        format: CheckFormat,
        #[arg(long, value_enum, help = level_help("a marker without a date", DEFAULT_UNSCHEDULED))]
        unscheduled: Option<Level>,
        #[arg(long, value_enum, help = level_help("a defer date that has come", DEFAULT_READY))]
        ready: Option<Level>,
        #[arg(long, value_enum, help = level_help("a due date that is over", DEFAULT_OVERDUE))]
        overdue: Option<Level>,
    },
    /// List every marker: syntax errors, overdue, ready, unscheduled, then deferred.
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
        /// Only overdue and ready markers.
        #[arg(long)]
        due: bool,
        /// Show the body of each marker; not with `--format json`.
        #[arg(long)]
        body: bool,
        /// Put the markers under headings; not with `--format json`.
        #[arg(long, value_enum)]
        group_by: Option<GroupBy>,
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
        help = level_help("wrong syntax, a forbidden word or a missing field", DEFAULT_SYNTAX)
    )]
    syntax: Option<Level>,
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
        Err(error) => return fail(&error),
    };
    let mut stdout = std::io::stdout().lock();
    match stdout
        .write_all(output.as_bytes())
        .and_then(|()| stdout.flush())
    {
        // A reader such as `head` may close the pipe early.
        Err(error) if error.kind() != ErrorKind::BrokenPipe => fail(&error.to_string()),
        _ => code,
    }
}

fn fail(error: &str) -> ExitCode {
    let label = colour(&std::io::stderr()).level(Level::Error);
    eprintln!("{label}: {error}");
    ExitCode::from(2)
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
        syntax: common.syntax,
        ..flags
    };
    report::read(paths, today, flags)
}

// Each stream is asked on its own, since one may be a pipe and the other a terminal.
fn colour(stream: &impl IsTerminal) -> Colour {
    // The old Windows console prints the codes as text, and newer terminals set one of these.
    let understands = !cfg!(windows)
        || ["WT_SESSION", "TERM", "TERM_PROGRAM"]
            .iter()
            .any(|name| std::env::var_os(name).is_some());
    Colour::new(
        understands && stream.is_terminal(),
        std::env::var_os("NO_COLOR").as_deref(),
    )
}

fn run(command: Command) -> Result<(String, ExitCode), String> {
    match command {
        Command::Lint { common, format } => {
            let report = read(&common, Levels::default())?;
            let found: Vec<&Found> = report.found.iter().collect();
            let problems: Vec<&Problem> = found.iter().flat_map(|one| &one.syntax).collect();
            let output = match format {
                Format::Text => {
                    output::problems_text(&report, &problems, colour(&std::io::stdout()))
                }
                Format::Json => output::json(report.today, &found, &problems),
            };
            Ok((output, code(&problems)))
        }
        Command::Check {
            common,
            format,
            unscheduled,
            ready,
            overdue,
        } => {
            let flags = Levels {
                unscheduled,
                ready,
                overdue,
                syntax: None,
            };
            let report = read(&common, flags)?;
            let found: Vec<&Found> = report.found.iter().collect();
            let problems: Vec<&Problem> = found
                .iter()
                .flat_map(|one| one.syntax.iter().chain(&one.date))
                .collect();
            let output = match format {
                CheckFormat::Text => {
                    output::problems_text(&report, &problems, colour(&std::io::stdout()))
                }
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
            body,
            group_by,
        } => {
            let text_only = [("--body", body), ("--group-by", group_by.is_some())];
            if matches!(format, Format::Json)
                && let Some((flag, _)) = text_only.iter().find(|(_, given)| *given)
            {
                return Err(format!("{flag} cannot be used with --format json"));
            }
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
                .filter(|one| {
                    let group = Group::by_date(&one.marker, report.today);
                    !due || matches!(group, Group::Overdue | Group::Ready)
                })
                .collect();
            // Stable, so markers of one day stay in order of path and line.
            found.sort_by_key(|one| {
                let group = Group::of(one, report.today);
                (group, one.marker.remind_on)
            });
            let output = match format {
                Format::Text => {
                    let stdout = std::io::stdout();
                    let window = terminal_size_of(&stdout)
                        .map(|(Width(columns), _)| usize::from(columns))
                        .filter(|columns| *columns > 0);
                    let view = View {
                        group_by,
                        body,
                        width: window.unwrap_or(DEFAULT_WIDTH),
                        cut: stdout.is_terminal(),
                    };
                    output::list_text(&report, &found, &view, colour(&stdout))
                }
                Format::Json => {
                    let problems: Vec<&Problem> =
                        found.iter().flat_map(|one| &one.syntax).collect();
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
