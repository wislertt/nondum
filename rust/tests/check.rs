mod common;

use common::{Repo, TODAY};

const DATES: &str = "\
// TODO: no date
// TODO(2027-06-01): not yet
// TODO(2027-03-01): ready today
// TODO(due=2027-03-10): inside the days before the due date
// TODO(2027-02-01, due=2027-03-01): due today
// TODO(2027-02-01, due=2027-02-28): overdue
";

fn head(left: &str, timing: &str) -> String {
    let space = 80 - left.chars().count();
    format!("{left}{timing:>space$}\n")
}

#[test]
fn each_marker_shows_its_level_and_syntax_message_then_the_totals() {
    let repo = Repo::new("check-shape");
    repo.file(
        "nondum.toml",
        "[markers.TODO]\n[markers.SOMEDAY]\ndue_days = false\n",
    )
    .file(
        "src/app.py",
        "# TODO(ana, 2026-12-06): drop the old flag\n\n\n\n\n\n\n\
             # TODO maya: this one has no colon in the right place\n",
    )
    .file(
        "src/tracker.py",
        "\n\n\n# TODO(sam, 2027-01-21): pad the id to 10 digits\n",
    )
    .file(
        "web/banner.ts",
        "\n\n\n\n// SOMEDAY: a dark theme for the banner\n",
    );

    let run = repo.run(&["list", "--check", "--today", "2027-01-01"]);

    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        [
            head(
                "● error  TODO  maya: this one has no colon in the right place",
                "syntax error"
            ),
            "         no `:` before the title\n         src/app.py:8\n\n".to_string(),
            head("● error  TODO  drop the old flag", "12 days late"),
            "         ana · src/app.py:1\n\n".to_string(),
            head(
                "● info   SOMEDAY  a dark theme for the banner",
                "unscheduled"
            ),
            "         web/banner.ts:5\n\n".to_string(),
            head("○        TODO  pad the id to 10 digits", "in 20 days"),
            "         sam · src/tracker.py:4\n\n".to_string(),
            "2 errors (1 syntax, 1 overdue), 1 info (unscheduled), 1 deferred. \
             Files checked: 4.\n"
                .to_string(),
        ]
        .concat()
    );
}

#[test]
fn each_date_has_its_level() {
    let repo = Repo::new("check-levels");
    repo.file("a.rs", DATES);

    let run = repo.run(&["list", "--check", "--today", TODAY]);

    assert_eq!(run.code, 1, "{}", run.stderr);
    let levels: Vec<String> = run
        .stdout
        .lines()
        .filter(|line| line.starts_with(['●', '○']))
        .map(|line| {
            line.split("  ").next().unwrap().to_string() + " " + line.rsplit("  ").next().unwrap()
        })
        .collect();
    assert_eq!(
        levels,
        [
            "● error 1 day late",
            "● warn due today",
            "● warn 9 days left",
            "● warn 14 days left",
            "● info unscheduled",
            "○ in 92 days",
        ]
    );
    assert!(
        run.stdout.ends_with(
            "\n\n1 error (overdue), 3 warnings (ready), 1 info (unscheduled), 1 deferred. \
             Files checked: 1.\n"
        ),
        "{}",
        run.stdout
    );
}

#[test]
fn a_check_with_nothing_wrong_says_so() {
    let repo = Repo::new("check-fine");
    repo.file("a.rs", "fn main() {}\n");
    let end = || repo.run(&["list", "--check", "--today", TODAY]).stdout;
    assert_eq!(end(), "No problems. Files checked: 1.\n");

    repo.file("a.rs", "// TODO(2027-06-01): not yet\n");
    let text = end();
    assert!(
        text.ends_with("\n\nNo problems, 1 deferred. Files checked: 1.\n"),
        "{text}"
    );
}

#[test]
fn a_flag_lowers_a_level() {
    let repo = Repo::new("check-flag");
    repo.file("a.rs", DATES);

    let run = repo.run(&["list", "--check", "--today", TODAY, "--overdue", "warn"]);

    assert_eq!(run.code, 0, "{}", run.stdout);
}

#[test]
fn only_warnings_exit_0_and_the_plain_list_never_fails() {
    let repo = Repo::new("check-warn");
    repo.file("a.rs", "// TODO(2027-03-01): ready today\n");
    let warned = repo.run(&["list", "--check", "--today", TODAY]);
    assert_eq!(warned.code, 0, "{}", warned.stderr);
    assert!(
        warned
            .stdout
            .ends_with("\n\n1 warning (ready). Files checked: 1.\n"),
        "{}",
        warned.stdout
    );

    repo.file("a.rs", DATES);
    assert_eq!(repo.run(&["list", "--today", TODAY]).code, 0);
}

#[test]
fn an_error_that_a_filter_hides_does_not_fail_the_run() {
    let repo = Repo::new("check-hidden");
    repo.file(
        "a.rs",
        "// TODO(ana, 2027-01-01): late\n// TODO(bo, 2027-03-01): ready\n",
    );

    for format in ["text", "json", "github"] {
        let run = repo.run(&[
            "list", "--check", "--today", TODAY, "--owner", "bo", "--format", format,
        ]);

        assert_eq!(run.code, 0, "{format}: {}", run.stdout);
        assert!(!run.stdout.contains("late"), "{format}: {}", run.stdout);
        assert!(run.stdout.contains("ready"), "{format}: {}", run.stdout);
    }
}

#[test]
fn a_marker_with_two_findings_counts_once_at_its_highest_level() {
    let repo = Repo::new("check-twice");
    repo.file("nondum.toml", "require = [\"owner\", \"link\"]\n")
        .file("a.rs", "// TODO: x\n");

    let run = repo.run(&["list", "--check", "--today", TODAY]);

    assert_eq!(
        run.stdout,
        [
            head("● error  TODO  x", "syntax error"),
            "         an owner is required\n         a link is required\n         a.rs:1\n\n"
                .to_string(),
            "1 error (syntax). Files checked: 2.\n".to_string(),
        ]
        .concat()
    );
}

#[test]
fn a_syntax_error_does_not_hide_a_date_that_came() {
    let repo = Repo::new("check-syntax-due");
    repo.file(
        "a.rs",
        "// TODO(2027-01-01) late\n// TODO(2027-03-01) today\n// TODO(2027-06-01) later\n// TODO never\n",
    );

    let run = repo.run(&["list", "--check", "--today", TODAY]);

    assert_eq!(run.code, 1, "{}", run.stderr);
    let messages = |title: &str| -> Vec<String> {
        let start = format!("● error  TODO  {title}  ");
        run.stdout
            .lines()
            .skip_while(|line| !line.starts_with(&start))
            .skip(1)
            .take_while(|line| !line.contains("a.rs:"))
            .map(|line| line.trim().to_string())
            .collect()
    };
    let syntax = "no `:` before the title";
    assert_eq!(messages("late"), [syntax, "overdue, due 2027-01-15"]);
    assert_eq!(messages("today"), [syntax, "ready since 2027-03-01"]);
    assert_eq!(messages("later"), [syntax]);
    assert_eq!(messages("never"), [syntax]);
    assert!(
        run.stdout
            .ends_with("\n\n4 errors (syntax). Files checked: 1.\n"),
        "{}",
        run.stdout
    );
}

#[test]
fn a_date_above_a_lowered_syntax_level_says_why_the_level_is_what_it_is() {
    let repo = Repo::new("check-syntax-overdue");
    repo.file("a.rs", "// TODO(2027-01-01) late and wrong\n");

    let run = repo.run(&["list", "--check", "--today", TODAY, "--syntax", "warn"]);

    assert_eq!(run.code, 1);
    assert!(
        run.stdout.contains(
            "         no `:` before the title\n         overdue, due 2027-01-15\n         a.rs:1\n"
        ),
        "{}",
        run.stdout
    );
}

#[test]
fn body_and_groups_work_with_check_in_text_alone() {
    let repo = Repo::new("check-body");
    repo.file("a.rs", "// TODO(ana, 2027-03-01): one\n// why\n");

    let run = repo.run(&[
        "list",
        "--check",
        "--today",
        TODAY,
        "--body",
        "--group-by",
        "owner",
    ]);

    assert!(
        run.stdout.starts_with("ana 1\n\n● warn   TODO  one  "),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout
            .contains("\n         why\n         ana · a.rs:1\n"),
        "{}",
        run.stdout
    );
    for format in ["json", "github"] {
        let run = repo.run(&["list", "--check", "--body", "--format", format]);

        assert_eq!(run.code, 2, "{format}: {}", run.stdout);
        assert!(run.stderr.contains(format), "{}", run.stderr);
    }
}

#[test]
fn a_level_flag_or_the_github_format_needs_check() {
    let repo = Repo::new("check-needed");

    for flags in [
        &["--overdue", "warn"][..],
        &["--ready", "warn"],
        &["--unscheduled", "warn"],
        &["--format", "github"],
    ] {
        let run = repo.run(&[&["list"], flags].concat());

        assert_eq!(run.code, 2, "{flags:?}: {}", run.stdout);
        assert!(run.stderr.contains("--check"), "{flags:?}: {}", run.stderr);
    }
}

#[test]
fn check_is_no_command() {
    let run = Repo::new("check-gone").run(&["check"]);

    assert_eq!(run.code, 2);
    assert!(
        run.stderr.contains("unrecognized subcommand"),
        "{}",
        run.stderr
    );
}

#[test]
fn a_mistyped_date_is_reported_too() {
    let repo = Repo::new("check-syntax");
    repo.file("a.rs", "// TODO(2027-02-30): typo\n");

    let run = repo.run(&["list", "--check", "--today", TODAY]);

    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(
        run.stdout.contains("         `2027-02-30` is not a date"),
        "{}",
        run.stdout
    );
}

#[test]
fn a_today_that_is_no_date_cannot_run() {
    let run = Repo::new("check-today").run(&["list", "--check", "--today", "soon"]);

    assert_eq!(run.code, 2);
}

#[test]
fn without_today_the_clock_is_read() {
    let repo = Repo::new("check-clock");
    repo.file("a.rs", "// TODO(2000-01-01): long ago\n");

    assert_eq!(repo.run(&["list", "--check"]).code, 1);
}
