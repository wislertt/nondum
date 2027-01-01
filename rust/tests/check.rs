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

#[test]
fn each_date_has_its_level() {
    let repo = Repo::new("check-levels");
    repo.file("a.rs", DATES);

    let run = repo.run(&["check", "--today", TODAY]);

    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "a.rs:1: info: TODO: unscheduled: no date\n\
         a.rs:3: warn: TODO: ready since 2027-03-01: ready today\n\
         a.rs:4: warn: TODO: ready since 2027-02-24: inside the days before the due date\n\
         a.rs:5: warn: TODO: ready since 2027-02-01: due today\n\
         a.rs:6: error: TODO: overdue, due 2027-02-28: overdue\n\
         \n\
         1 error, 3 warnings, 1 info. Files checked: 1.\n"
    );
}

#[test]
fn a_flag_lowers_a_level() {
    let repo = Repo::new("check-flag");
    repo.file("a.rs", DATES);

    let run = repo.run(&["check", "--today", TODAY, "--overdue", "warn"]);

    assert_eq!(run.code, 0, "{}", run.stdout);
}

#[test]
fn a_mistyped_date_is_reported_too() {
    let repo = Repo::new("check-syntax");
    repo.file("a.rs", "// TODO(2027-02-30): typo\n");

    let run = repo.run(&["check", "--today", TODAY]);

    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(
        run.stdout
            .contains("a.rs:1: error: TODO: `2027-02-30` is not a date"),
        "{}",
        run.stdout
    );
}

#[test]
fn a_today_that_is_no_date_cannot_run() {
    let run = Repo::new("check-today").run(&["check", "--today", "soon"]);

    assert_eq!(run.code, 2);
}

#[test]
fn without_today_the_clock_is_read() {
    let repo = Repo::new("check-clock");
    repo.file("a.rs", "// TODO(2000-01-01): long ago\n");

    assert_eq!(repo.run(&["check"]).code, 1);
}
