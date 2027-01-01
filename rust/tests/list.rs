mod common;

use common::{Repo, TODAY};

const CODE: &str = "\
// TODO: no date
// TODO(ana, 2027-05-01): later
// TODO(bo, 2027-02-20): started lately
// TODO(2027-04-01): sooner
// HACK(ana, 2027-01-01): long overdue
// TODO wrong
";

#[test]
fn groups_come_overdue_ready_unscheduled_deferred_each_by_date() {
    let repo = Repo::new("list-order");
    repo.file("a.rs", CODE);

    let run = repo.run(&["list", "--today", TODAY]);

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "Overdue (1)\n  \
           long overdue\n    \
             HACK  ana  45 days late, due 2027-01-15      a.rs:5\n\
         \n\
         Ready (1)\n  \
           started lately\n    \
             TODO  bo  due in 5 days, 2027-03-06          a.rs:3\n\
         \n\
         Unscheduled (2)\n  \
           no date\n    \
             TODO                                         a.rs:1\n  \
           wrong\n    \
             TODO                                         a.rs:6\n    \
             error: TODO: no `:` before the title\n\
         \n\
         Deferred (2)\n  \
           sooner\n    \
             TODO  ready in 31 days, 2027-04-01           a.rs:4\n  \
           later\n    \
             TODO  ana  ready in 61 days, 2027-05-01      a.rs:2\n\
         \n\
         6 markers. Files checked: 1.\n"
    );
}

#[test]
fn days_read_well_at_zero_and_one_and_without_a_due_date() {
    let repo = Repo::new("list-days");
    repo.file(
        "nondum.toml",
        "[markers.TODO]\n[markers.SOMEDAY]\ndue = false\n",
    )
    .file(
        "a.rs",
        "// TODO(due=2027-02-28): a\n\
         // TODO(due=2027-03-01): b\n\
         // TODO(due=2027-03-02): c\n\
         // TODO(2027-03-02): d\n\
         // SOMEDAY(2027-02-20): e\n\
         // TODO:\n",
    );

    let run = repo.run(&["list", "--today", TODAY]);

    for wanted in [
        "TODO  1 day late, due 2027-02-28 ",
        "TODO  due today, 2027-03-01 ",
        "TODO  due in 1 day, 2027-03-02 ",
        "TODO  ready in 1 day, 2027-03-02 ",
        "SOMEDAY  ready since 2027-02-20 ",
        "  (no title)\n",
    ] {
        assert!(run.stdout.contains(wanted), "{wanted}: {}", run.stdout);
    }
}

#[test]
fn filters_narrow_the_list() {
    let repo = Repo::new("list-filters");
    repo.file("a.rs", CODE);
    let count = |args: &[&str]| {
        let run = repo.run(&[&["list", "--today", TODAY], args].concat());
        assert_eq!(run.code, 0, "{}", run.stderr);
        run.stdout
            .lines()
            .filter(|line| line.contains("  a.rs:"))
            .count()
    };

    assert_eq!(count(&["--due"]), 2);
    assert_eq!(count(&["--owner", "ana"]), 2);
    assert_eq!(count(&["--marker", "HACK"]), 1);
    assert_eq!(count(&["--marker", "HACK", "--marker", "TODO"]), 6);
    assert_eq!(count(&["--owner", "ana", "--due"]), 1);
}

#[test]
fn several_paths_may_be_several_repos() {
    let repo = Repo::new("list-repos");
    repo.file("one/.git/HEAD", "")
        .file("one/nondum.toml", "[markers.NOTE]\n")
        .file("one/a.rs", "// NOTE: theirs\n// TODO: not here\n")
        .file("two/.git/HEAD", "")
        .file("two/b.rs", "// NOTE: not here\n// TODO: theirs\n");

    let run = repo.run(&["list", "one", "two"]);

    let places: Vec<String> = run
        .stdout
        .lines()
        .filter(|line| line.starts_with("    "))
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect();
    assert_eq!(places, ["NOTE one/a.rs:1", "TODO two/b.rs:2"]);
    assert!(run.stdout.contains("2 markers."), "{}", run.stdout);
}

#[test]
fn a_github_format_is_for_check_only() {
    let repo = Repo::new("list-github");

    assert_eq!(repo.run(&["list", "--format", "github"]).code, 2);
    assert_eq!(repo.run(&["lint", "--format", "github"]).code, 2);
}

#[test]
fn a_pipe_gets_no_colour_even_when_colour_is_forced() {
    let repo = Repo::new("list-pipe");
    repo.file("a.rs", CODE);

    for args in [
        &["list"][..],
        &["list", "--format", "json"],
        &["check"],
        &["check", "--format", "json"],
        &["check", "--format", "github"],
        &["lint"],
    ] {
        let run = repo.run_forcing_colour(args);

        assert!(!run.stdout.contains('\u{1b}'), "{args:?}: {:?}", run.stdout);
    }
}

#[cfg(unix)]
#[test]
fn a_terminal_escape_in_a_title_is_not_printed() {
    let repo = Repo::new("list-escape");
    repo.file("a.rs", "// TODO: red \u{1b}[31m\rdone\n");

    let run = repo.run(&["list"]);

    assert!(!run.stdout.contains(['\u{1b}', '\r']), "{:?}", run.stdout);
    assert!(run.stdout.contains("done"), "{:?}", run.stdout);
}
