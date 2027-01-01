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
fn one_line_each_overdue_ready_deferred_unscheduled_each_by_date() {
    let repo = Repo::new("list-order");
    repo.file("a.rs", CODE);

    let run = repo.run(&["list", "--today", TODAY]);

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "a.rs:5  45 days late  HACK  long overdue  ana\n\
         a.rs:3  5 days left   TODO  started lately  bo\n\
         a.rs:4  in 31 days    TODO  sooner\n\
         a.rs:2  in 61 days    TODO  later  ana\n\
         a.rs:1  unscheduled   TODO  no date\n\
         a.rs:6  unscheduled   TODO  wrong\n  \
           error: TODO: no `:` before the title\n\
         \n\
         6 markers: 1 overdue, 1 ready, 2 deferred, 2 unscheduled. Files checked: 1.\n"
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
         // SOMEDAY(2027-02-28): e\n\
         // SOMEDAY(2027-03-01): f\n\
         // TODO:\n",
    );

    let run = repo.run(&["list", "--today", TODAY]);

    assert_eq!(
        run.stdout,
        "a.rs:1  1 day late       TODO     a\n\
         a.rs:2  due today        TODO     b\n\
         a.rs:3  1 day left       TODO     c\n\
         a.rs:5  ready for 1 day  SOMEDAY  e\n\
         a.rs:6  ready today      SOMEDAY  f\n\
         a.rs:4  in 1 day         TODO     d\n\
         a.rs:7  unscheduled      TODO     (no title)\n  \
           error: TODO: the title is missing\n\
         \n\
         7 markers: 1 overdue, 4 ready, 1 deferred, 1 unscheduled. Files checked: 2.\n"
    );
}

#[test]
fn a_state_with_no_marker_is_left_out_of_the_last_line() {
    let repo = Repo::new("list-counts");
    repo.file("a.rs", "// TODO: one\n");

    let run = repo.run(&["list"]);

    assert!(
        run.stdout
            .ends_with("\n1 marker: 1 unscheduled. Files checked: 1.\n"),
        "{}",
        run.stdout
    );

    repo.file("a.rs", "fn main() {}\n");
    assert_eq!(repo.run(&["list"]).stdout, "0 markers. Files checked: 1.\n");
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
            .filter(|line| line.starts_with("a.rs:"))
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

    assert!(
        run.stdout.starts_with(
            "one/a.rs:1  unscheduled  NOTE  theirs\n\
             two/b.rs:2  unscheduled  TODO  theirs\n"
        ),
        "{}",
        run.stdout
    );
    assert!(run.stdout.contains("2 markers:"), "{}", run.stdout);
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

const GROUPED: &str = "\
// TODO(2027-04-01): sooner
// HACK(bo, 2027-01-01): long overdue
// TODO wrong
";

fn grouped(by: &str) -> String {
    let repo = Repo::new(&format!("list-by-{by}"));
    repo.file("b.rs", GROUPED)
        .file("a.rs", "// TODO(ana, 2027-02-20): started lately\n");
    let run = repo.run(&["list", "--today", TODAY, "--group-by", by]);
    assert_eq!(run.code, 0, "{}", run.stderr);
    run.stdout
}

const TOTAL: &str = "4 markers: 1 overdue, 1 ready, 1 deferred, 1 unscheduled. Files checked: 2.\n";

#[test]
fn groups_by_status_stand_in_the_order_of_the_states() {
    assert_eq!(
        grouped("status"),
        format!(
            "Overdue (1)\n\
             b.rs:2  45 days late  HACK  long overdue  bo\n\
             \n\
             Ready (1)\n\
             a.rs:1  5 days left   TODO  started lately  ana\n\
             \n\
             Deferred (1)\n\
             b.rs:1  in 31 days    TODO  sooner\n\
             \n\
             Unscheduled (1)\n\
             b.rs:3  unscheduled   TODO  wrong\n  \
               error: TODO: no `:` before the title\n\
             \n\
             {TOTAL}"
        )
    );
}

#[test]
fn groups_by_marker_stand_by_name_with_one_padding_over_all() {
    assert_eq!(
        grouped("marker"),
        format!(
            "HACK (1)\n\
             b.rs:2  45 days late  HACK  long overdue  bo\n\
             \n\
             TODO (3)\n\
             a.rs:1  5 days left   TODO  started lately  ana\n\
             b.rs:1  in 31 days    TODO  sooner\n\
             b.rs:3  unscheduled   TODO  wrong\n  \
               error: TODO: no `:` before the title\n\
             \n\
             {TOTAL}"
        )
    );
}

#[test]
fn groups_by_owner_put_markers_without_one_last() {
    assert_eq!(
        grouped("owner"),
        format!(
            "ana (1)\n\
             a.rs:1  5 days left   TODO  started lately  ana\n\
             \n\
             bo (1)\n\
             b.rs:2  45 days late  HACK  long overdue  bo\n\
             \n\
             No owner (2)\n\
             b.rs:1  in 31 days    TODO  sooner\n\
             b.rs:3  unscheduled   TODO  wrong\n  \
               error: TODO: no `:` before the title\n\
             \n\
             {TOTAL}"
        )
    );
}

#[test]
fn groups_by_file_stand_by_path() {
    assert_eq!(
        grouped("file"),
        format!(
            "a.rs (1)\n\
             a.rs:1  5 days left   TODO  started lately  ana\n\
             \n\
             b.rs (3)\n\
             b.rs:2  45 days late  HACK  long overdue  bo\n\
             b.rs:1  in 31 days    TODO  sooner\n\
             b.rs:3  unscheduled   TODO  wrong\n  \
               error: TODO: no `:` before the title\n\
             \n\
             {TOTAL}"
        )
    );
}

#[test]
fn json_has_no_groups() {
    let repo = Repo::new("list-by-json");

    let run = repo.run(&["list", "--group-by", "file", "--format", "json"]);

    assert_eq!(run.code, 2);
    assert_eq!(run.stdout, "");
    assert!(run.stderr.contains("--group-by"), "{}", run.stderr);
}
