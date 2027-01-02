use std::io::{ErrorKind, IsTerminal, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use clap::builder::styling::{AnsiColor, Styles};
use clap::{Args, CommandFactory, Parser, Subcommand, ValueEnum};
use jiff::ZonedDateTime;
use jiff::civil::Date;
use terminal_size::{Width, terminal_size_of};

mod config;
mod files;
mod output;
mod parser;
mod projects;
mod report;
mod scanner;
mod view;

use config::{
    Config, DEFAULT_OVERDUE, DEFAULT_READY, DEFAULT_SYNTAX, DEFAULT_UNSCHEDULED, Level, Levels,
};
use output::{Colour, GroupBy, Layout, Look};
use report::{Found, Group, Problem, Report};
use view::View;

const DEFAULT_WIDTH: usize = 80;

// The colours uv gives its help.
const HELP_STYLES: Styles = Styles::styled()
    .header(AnsiColor::Green.on_default().bold())
    .usage(AnsiColor::Green.on_default().bold())
    .literal(AnsiColor::Cyan.on_default().bold())
    .placeholder(AnsiColor::Cyan.on_default());

/// A TODO tracker. Get things done at the right time. Nothing gets forgotten.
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
    /// List every marker: syntax errors, overdue, ready, unscheduled, then deferred.
    List {
        #[command(flatten)]
        common: Common,
        /// Use this view of `nondum.toml`; a flag replaces the same key of it.
        #[arg(long)]
        view: Option<String>,
        /// Use no view: every marker, in one flat list.
        #[arg(long, conflicts_with = "view")]
        no_view: bool,
        /// Check the dates and the syntax: show each level, and exit 1 on an error.
        #[arg(long)]
        check: bool,
        #[arg(long, value_enum, default_value_t = ListFormat::Text, requires_if("github", "check"))]
        format: ListFormat,
        #[arg(long, value_enum, requires = "check", help = level_help("a marker without a date, with --check", DEFAULT_UNSCHEDULED))]
        unscheduled: Option<Level>,
        #[arg(long, value_enum, requires = "check", help = level_help("a defer date that has come, with --check", DEFAULT_READY))]
        ready: Option<Level>,
        #[arg(long, value_enum, requires = "check", help = level_help("a due date that is over, with --check", DEFAULT_OVERDUE))]
        overdue: Option<Level>,
        #[command(flatten)]
        typed: View,
        /// Short for --status overdue --status ready.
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
enum ListFormat {
    Text,
    Json,
    /// The text of a GitHub issue, with --check; empty when there is nothing to remind of.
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
    let label = colour(&std::io::stderr()).error_label();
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
                    let wrong: Vec<&Found> = found
                        .into_iter()
                        .filter(|one| !one.syntax.is_empty())
                        .collect();
                    text(&report, &wrong, Look::Lint, Vec::new(), false)
                }
                Format::Json => output::json(report.today, &found, &problems),
            };
            Ok((output, code(&problems)))
        }
        Command::List {
            common,
            view,
            no_view,
            check,
            format,
            unscheduled,
            ready,
            overdue,
            mut typed,
            due,
        } => {
            if due {
                typed.status.extend([Group::Overdue, Group::Ready]);
            }
            let text_only = [
                ("--body", typed.body),
                ("--group-by", !typed.group_by.is_empty()),
            ];
            if !matches!(format, ListFormat::Text)
                && let Some((flag, _)) = text_only.iter().find(|(_, given)| *given)
            {
                let name = format.to_possible_value().expect("no format is hidden");
                return Err(format!(
                    "{flag} cannot be used with --format {}",
                    name.get_name()
                ));
            }
            if let Some(name) = typed.repeated_grouping() {
                return Err(format!("--group-by names `{name}` twice"));
            }
            let flags = Levels {
                unscheduled,
                ready,
                overdue,
                syntax: None,
            };
            let report = read(&common, flags)?;
            let is_text = matches!(format, ListFormat::Text);
            let is_typed = view.is_some();
            let chosen = match view {
                Some(name) => Some(typed_view(&report.configs, &name)?),
                None if no_view || check || !is_text => None,
                None => default_view(&report.configs)?,
            };
            let (view_name, view) = chosen.unwrap_or_default();
            let view = view.without(&typed);
            let asked = report
                .found
                .iter()
                .filter(|one| typed.keeps(one, report.today));
            let (mut found, hidden): (Vec<&Found>, Vec<&Found>) =
                asked.partition(|one| view.keeps(one, report.today));
            // The JSON and the issue of a check go by path and line.
            if !check || is_text {
                // Stable, so markers of one day stay in order of path and line.
                found.sort_by_key(|one| {
                    let group = Group::of(one, report.today);
                    (group, one.marker.remind_on)
                });
            }
            let problems: Vec<&Problem> = found
                .iter()
                .flat_map(|one| one.syntax.iter().chain(one.date.iter().filter(|_| check)))
                .collect();
            let output = match format {
                ListFormat::Text => {
                    let look = if check { Look::Check } else { Look::List };
                    let group_by = [typed.group_by, view.group_by].concat();
                    let body = typed.body || view.body;
                    let mut text = text(&report, &found, look, group_by, body);
                    if !hidden.is_empty() {
                        let colour = colour(&std::io::stdout());
                        text.push_str(&output::hidden_line(
                            &view_name,
                            is_typed,
                            hidden.len(),
                            colour,
                        ));
                    }
                    text
                }
                ListFormat::Json => output::json(report.today, &found, &problems),
                ListFormat::Github => output::github(report.today, &found),
            };
            let code = if check {
                code(&problems)
            } else {
                ExitCode::SUCCESS
            };
            Ok((output, code))
        }
    }
}

fn typed_view(configs: &[Arc<Config>], name: &str) -> Result<(String, View), String> {
    match configs {
        [config] => config.view(name),
        _ => Err("--view needs one `nondum.toml`, and these paths use different ones".to_string()),
    }
}

// A view of one repo must not hide the markers of another.
fn default_view(configs: &[Arc<Config>]) -> Result<Option<(String, View)>, String> {
    match configs {
        [config] => config.default_view(),
        _ => Ok(None),
    }
}

fn text(
    report: &Report,
    found: &[&Found],
    look: Look,
    group_by: Vec<GroupBy>,
    body: bool,
) -> String {
    let stdout = std::io::stdout();
    let window = terminal_size_of(&stdout)
        .map(|(Width(columns), _)| usize::from(columns))
        .filter(|columns| *columns > 0);
    let layout = Layout {
        look,
        group_by,
        body,
        width: window.unwrap_or(DEFAULT_WIDTH),
        cut: stdout.is_terminal(),
    };
    output::list_text(report, found, &layout, colour(&stdout))
}

fn code(problems: &[&Problem]) -> ExitCode {
    if problems.iter().any(|problem| problem.level == Level::Error) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
