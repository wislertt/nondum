mod common;

use common::{Repo, TODAY};

const CODE: &str = "\
// TODO: no date
// TODO(ana, 2027-05-01): later
// TODO(bo, 2027-02-20): passed lately
// TODO(2027-04-01): sooner
// HACK(ana, 2027-01-01): long overdue
// TODO wrong
";

#[test]
fn passed_dates_come_first_then_by_date_then_no_date() {
    let repo = Repo::new("list-order");
    repo.file("a.rs", CODE);

    let run = repo.run(&["list", "--today", TODAY]);

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "Passed:\n  \
           a.rs:5: HACK(ana, 2027-01-01, due=2027-01-15): long overdue [overdue]\n  \
           a.rs:3: TODO(bo, 2027-02-20, due=2027-03-06): passed lately\n\
         \n\
         Later:\n  \
           a.rs:4: TODO(2027-04-01, due=2027-04-15): sooner\n  \
           a.rs:2: TODO(ana, 2027-05-01, due=2027-05-15): later\n\
         \n\
         No date:\n  \
           a.rs:1: TODO: no date\n  \
           a.rs:6: TODO: wrong\n    \
             error: TODO: no `:` before the title\n\
         \n\
         6 markers. Files checked: 1.\n"
    );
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
            .filter(|line| line.starts_with("  a.rs"))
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

    assert!(run.stdout.contains("one/a.rs:1: NOTE"), "{}", run.stdout);
    assert!(run.stdout.contains("two/b.rs:2: TODO"), "{}", run.stdout);
    assert!(run.stdout.contains("2 markers."), "{}", run.stdout);
}

#[test]
fn a_github_format_is_for_check_only() {
    let repo = Repo::new("list-github");

    assert_eq!(repo.run(&["list", "--format", "github"]).code, 2);
    assert_eq!(repo.run(&["lint", "--format", "github"]).code, 2);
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
