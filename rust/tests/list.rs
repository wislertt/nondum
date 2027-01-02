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

fn head(left: &str, timing: &str) -> String {
    let space = 80 - left.chars().count();
    format!("{left}{timing:>space$}\n")
}

#[test]
fn two_lines_each_syntax_error_overdue_ready_unscheduled_deferred_each_by_date() {
    let repo = Repo::new("list-order");
    repo.file("a.rs", CODE);

    let run = repo.run(&["list", "--today", TODAY]);

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        [
            head("● TODO  wrong", "syntax error"),
            "  a.rs:6\n\n".to_string(),
            head("● HACK  long overdue", "45 days late"),
            "  ana · a.rs:5\n\n".to_string(),
            head("● TODO  started lately", "5 days left"),
            "  bo · a.rs:3\n\n".to_string(),
            head("● TODO  no date", "unscheduled"),
            "  a.rs:1\n\n".to_string(),
            head("○ TODO  sooner", "in 31 days"),
            "  a.rs:4\n\n".to_string(),
            head("○ TODO  later", "in 61 days"),
            "  ana · a.rs:2\n\n".to_string(),
            "6 markers: 1 syntax error, 1 overdue, 1 ready, 1 unscheduled, 2 deferred. \
             Files checked: 1.\n\
             What is wrong with the syntax: nondum lint\n"
                .to_string(),
        ]
        .concat()
    );
}

#[test]
fn days_read_well_at_zero_and_one_and_without_a_due_date() {
    let repo = Repo::new("list-days");
    repo.file(
        "nondum.toml",
        "[markers.TODO]\n[markers.SOMEDAY]\ndue_days = false\n",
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
        [
            head("● TODO  (no title)", "syntax error"),
            "  a.rs:7\n\n".to_string(),
            head("● TODO  a", "1 day late"),
            "  a.rs:1\n\n".to_string(),
            head("● TODO  b", "due today"),
            "  a.rs:2\n\n".to_string(),
            head("● TODO  c", "1 day left"),
            "  a.rs:3\n\n".to_string(),
            head("● SOMEDAY  e", "ready for 1 day"),
            "  a.rs:5\n\n".to_string(),
            head("● SOMEDAY  f", "ready today"),
            "  a.rs:6\n\n".to_string(),
            head("○ TODO  d", "in 1 day"),
            "  a.rs:4\n\n".to_string(),
            "7 markers: 1 syntax error, 1 overdue, 4 ready, 1 deferred. Files checked: 2.\n\
             What is wrong with the syntax: nondum lint\n"
                .to_string(),
        ]
        .concat()
    );
}

#[test]
fn a_syntax_error_stands_first_and_due_still_goes_by_the_dates() {
    let repo = Repo::new("list-syntax");
    repo.file(
        "a.rs",
        "// TODO(2027-01-01): fine\n// TODO(2027-01-01) late and wrong\n// TODO wrong\n",
    );

    let run = repo.run(&["list", "--today", TODAY, "--due", "--syntax", "warn"]);

    assert_eq!(
        run.stdout,
        [
            head("● TODO  late and wrong", "syntax error"),
            "  a.rs:2\n\n".to_string(),
            head("● TODO  fine", "45 days late"),
            "  a.rs:1\n\n".to_string(),
            "2 markers: 1 syntax error, 1 overdue. Files checked: 1.\n\
             What is wrong with the syntax: nondum lint\n"
                .to_string(),
        ]
        .concat()
    );
}

#[test]
fn the_body_stands_between_the_two_lines_only_when_asked() {
    let repo = Repo::new("list-body");
    repo.file(
        "a.rs",
        "// TODO(ana): one\n// first line\n//   second line\n",
    );

    let plain = repo.run(&["list"]);
    let full = repo.run(&["list", "--body"]);

    assert!(!plain.stdout.contains("first line"), "{}", plain.stdout);
    assert!(
        full.stdout.starts_with(
            &[
                head("● TODO  one", "unscheduled"),
                "  first line\n  second line\n  ana · a.rs:1\n".to_string(),
            ]
            .concat()
        ),
        "{}",
        full.stdout
    );
}

#[test]
fn json_always_has_the_body_so_it_refuses_the_flag() {
    let repo = Repo::new("list-body-json");

    let run = repo.run(&["list", "--body", "--format", "json"]);

    assert_eq!(run.code, 2);
    assert_eq!(run.stdout, "");
    assert!(run.stderr.contains("--body"), "{}", run.stderr);
}

#[test]
fn a_pipe_cuts_nothing_and_a_long_title_pushes_the_timing() {
    let repo = Repo::new("list-long");
    let long = "word ".repeat(30);
    let long = long.trim_end();
    repo.file("a.rs", &format!("// TODO: {long}\n// {long}\n"));

    let run = repo.run(&["list", "--body"]);

    assert!(
        run.stdout.starts_with(&format!(
            "● TODO  {long}  unscheduled\n  {long}\n  a.rs:1\n"
        )),
        "{}",
        run.stdout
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
            .filter(|line| line.contains("a.rs:"))
            .count()
    };

    assert_eq!(count(&["--due"]), 2);
    assert_eq!(count(&["--owner", "ana"]), 2);
    assert_eq!(count(&["--marker", "HACK"]), 1);
    assert_eq!(count(&["--marker", "HACK", "--marker", "TODO"]), 6);
    assert_eq!(count(&["--owner", "ana", "--due"]), 1);
    assert_eq!(count(&["--no-owner"]), 3);
    assert_eq!(count(&["--no-owner", "--owner", "bo"]), 4);
    assert_eq!(count(&["--no-owner", "--status", "deferred"]), 1);
}

#[test]
fn a_status_picks_what_is_shown_under_it_and_the_date_a_syntax_error_hides() {
    let repo = Repo::new("list-status");
    repo.file(
        "a.rs",
        "// TODO: unscheduled\n\
         // TODO(2027-05-01): deferred\n\
         // TODO(2027-02-20): ready\n\
         // TODO(2027-01-01): overdue\n\
         // TODO(2027-02-20) ready and wrong\n\
         // TODO(2027-01-01) overdue and wrong\n\
         // TODO unscheduled and wrong\n\
         // TODO(ana, 2099-01-01, owner=bo): deferred and wrong\n",
    );
    let run = |args: &[&str]| {
        let run = repo.run(&[&["list", "--today", TODAY], args].concat());
        assert_eq!(run.code, 0, "{}", run.stderr);
        run.stdout
    };
    let titles = |args: &[&str]| -> Vec<String> {
        run(args)
            .lines()
            .filter_map(|line| line.split_once(" TODO  "))
            .map(|(_, rest)| rest.split("  ").next().unwrap().to_string())
            .collect()
    };

    assert_eq!(
        titles(&["--status", "syntax-error"]),
        [
            "unscheduled and wrong",
            "overdue and wrong",
            "ready and wrong",
            "deferred and wrong"
        ]
    );
    assert_eq!(
        titles(&["--status", "overdue"]),
        ["overdue and wrong", "overdue"]
    );
    assert_eq!(titles(&["--status", "ready"]), ["ready and wrong", "ready"]);
    assert_eq!(titles(&["--status", "unscheduled"]), ["unscheduled"]);
    assert_eq!(titles(&["--status", "deferred"]), ["deferred"]);
    assert_eq!(
        titles(&["--status", "deferred", "--status", "unscheduled"]),
        ["unscheduled", "deferred"]
    );
    assert_eq!(
        run(&["--due"]),
        run(&["--status", "overdue", "--status", "ready"])
    );
    assert_eq!(titles(&["--due", "--status", "deferred"]).len(), 5);
}

#[test]
fn filters_take_no_comma_list() {
    let repo = Repo::new("list-comma");
    repo.file("a.rs", "// TODO(ana): a\n// HACK(bo): b\n");

    assert_eq!(repo.run(&["list", "--status", "ready,overdue"]).code, 2);
    for args in [["--owner", "ana,bo"], ["--marker", "TODO,HACK"]] {
        let run = repo.run(&[&["list"], &args[..]].concat());
        assert_eq!(run.stdout, "0 markers. Files checked: 1.\n", "{args:?}");
    }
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

    assert_eq!(
        run.stdout,
        [
            head("● NOTE  theirs", "unscheduled"),
            "  one/a.rs:1\n\n".to_string(),
            head("● TODO  theirs", "unscheduled"),
            "  two/b.rs:2\n\n".to_string(),
            "2 markers: 2 unscheduled. Files checked: 3.\n".to_string(),
        ]
        .concat()
    );
}

#[test]
fn lint_has_no_github_format() {
    let repo = Repo::new("list-github");

    assert_eq!(repo.run(&["lint", "--format", "github"]).code, 2);
}

#[test]
fn a_pipe_gets_no_colour_even_when_colour_is_forced() {
    let repo = Repo::new("list-pipe");
    repo.file("a.rs", CODE);

    for args in [
        &["list"][..],
        &["list", "--body", "--group-by", "status"],
        &["list", "--format", "json"],
        &["list", "--check"],
        &["list", "--check", "--format", "json"],
        &["list", "--check", "--format", "github"],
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
    repo.file("a.rs", "// TODO: red \u{1b}[31m\rdone\n// body \u{9b}2J\n");

    let run = repo.run(&["list", "--body"]);

    assert!(
        !run.stdout.contains(['\u{1b}', '\u{9b}', '\r']),
        "{:?}",
        run.stdout
    );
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

const TOTAL: &str = "4 markers: 1 syntax error, 1 overdue, 1 ready, 1 deferred. Files checked: 2.\n\
                     What is wrong with the syntax: nondum lint\n";

fn overdue() -> String {
    head("● HACK  long overdue", "45 days late") + "  bo · b.rs:2\n"
}

fn ready() -> String {
    head("● TODO  started lately", "5 days left") + "  ana · a.rs:1\n"
}

fn deferred() -> String {
    head("○ TODO  sooner", "in 31 days") + "  b.rs:1\n"
}

fn wrong() -> String {
    head("● TODO  wrong", "syntax error") + "  b.rs:3\n"
}

fn groups(groups: &[(&str, &[String])]) -> String {
    let blocks: Vec<String> = groups
        .iter()
        .map(|(heading, markers)| format!("{heading}\n\n{}", markers.join("\n")))
        .collect();
    format!("{}\n{TOTAL}", blocks.join("\n\n"))
}

#[test]
fn groups_by_status_stand_in_the_order_of_the_states() {
    assert_eq!(
        grouped("status"),
        groups(&[
            ("Syntax error 1", &[wrong()]),
            ("Overdue 1", &[overdue()]),
            ("Ready 1", &[ready()]),
            ("Deferred 1", &[deferred()]),
        ])
    );
}

#[test]
fn groups_by_marker_leave_the_word_out_and_start_with_todo() {
    let without_word = |marker: String, word: &str| {
        let space = " ".repeat(word.len() + 2);
        marker
            .replacen(&format!("{word}  "), "", 1)
            .replacen("   ", &format!("   {space}"), 1)
    };
    assert_eq!(
        grouped("marker"),
        groups(&[
            (
                "TODO 3",
                &[wrong(), ready(), deferred()].map(|marker| without_word(marker, "TODO"))
            ),
            ("HACK 1", &[without_word(overdue(), "HACK")]),
        ])
    );
}

fn headings(repo: &Repo, args: &[&str]) -> Vec<String> {
    let run = repo.run(&[&["list", "--today", TODAY], args].concat());
    assert_eq!(run.code, 0, "{}", run.stderr);
    let lines: Vec<&str> = run.stdout.lines().collect();
    lines
        .windows(2)
        .filter(|pair| pair[1].is_empty() && !pair[0].is_empty() && !pair[0].starts_with(' '))
        .map(|pair| pair[0].to_string())
        .collect()
}

#[test]
fn groups_by_marker_follow_the_config_then_its_forbidden_words() {
    let repo = Repo::new("list-by-marker-config");
    let code = "// ALPHA: x\n// MIKE: x\n// ZULU: x\n// BAD: x\n// WORSE: x\n";
    repo.file("a.rs", code).file(
        "nondum.toml",
        "forbidden = [\"WORSE\", \"BAD\", \"WORSE\"]\n\
         [markers.ZULU.levels]\nready = \"info\"\n[markers.ALPHA]\n[markers.MIKE]\n",
    );
    let order = ["ZULU 1", "ALPHA 1", "MIKE 1", "WORSE 1", "BAD 1"];
    assert_eq!(headings(&repo, &["--group-by", "marker"]), order);

    repo.file(
        "nondum.toml",
        "forbidden = [\"WORSE\", \"BAD\"]\nmarkers = { ZULU = {}, ALPHA = {}, MIKE = {} }\n",
    );
    assert_eq!(headings(&repo, &["--group-by", "marker"]), order);
}

#[test]
fn groups_by_marker_follow_the_first_config_of_several() {
    let repo = Repo::new("list-by-marker-repos");
    repo.file("one/.git/HEAD", "")
        .file("one/nondum.toml", "[markers.ZULU]\n[markers.MIKE]\n")
        .file("one/a.rs", "// MIKE: x\n// ZULU: x\n")
        .file("two/.git/HEAD", "")
        .file(
            "two/nondum.toml",
            "[markers.GOLF]\n[markers.ALPHA]\n[markers.MIKE]\n",
        )
        .file("two/b.rs", "// ALPHA: x\n// GOLF: x\n// MIKE: x\n");

    assert_eq!(
        headings(&repo, &["one", "two", "--group-by", "marker"]),
        ["ZULU 1", "MIKE 2", "ALPHA 1", "GOLF 1"]
    );
    assert_eq!(
        headings(&repo, &["two", "one", "--group-by", "marker"]),
        ["GOLF 1", "ALPHA 1", "MIKE 2", "ZULU 1"]
    );
}

#[test]
fn several_groupings_share_one_heading_the_first_one_outside() {
    let repo = Repo::new("list-by-several");
    repo.file(
        "a.rs",
        "// HACK(ana): a\n// TODO(bo): b\n// TODO: c\n// TODO(ana): d\n// TODO(ana): e\n",
    );

    assert_eq!(
        headings(&repo, &["--group-by", "owner,marker"]),
        [
            "ana · TODO 2",
            "ana · HACK 1",
            "bo · TODO 1",
            "No owner · TODO 1"
        ]
    );
    assert_eq!(
        headings(&repo, &["--group-by", "marker,status,owner,file"]),
        [
            "TODO · Unscheduled · ana · a.rs 2",
            "TODO · Unscheduled · bo · a.rs 1",
            "TODO · Unscheduled · No owner · a.rs 1",
            "HACK · Unscheduled · ana · a.rs 1",
        ]
    );
    let text = repo.run(&["list", "--group-by", "owner,marker"]).stdout;
    assert!(
        text.starts_with(&format!("ana · TODO 2\n\n{}", head("● d", "unscheduled"))),
        "{text}"
    );
}

#[test]
fn projects_head_their_files_by_path_the_deepest_one_first_in_line() {
    let repo = Repo::new("list-by-project");
    repo.file(
        "nondum.toml",
        "projects = [\"services/*\", \"services/*/*/\", \"web\"]\n",
    );
    for path in [
        "web/a.ts",
        "webs/a.ts",
        "services/a.rs",
        "services/pay/a.rs",
        "services/pay/api/a.rs",
        "services/pay/api/src/deep/b.rs",
        "services/mail/api/a.rs",
        "a.rs",
        "web.ts",
    ] {
        repo.file(path, "// TODO: x\n");
    }
    let expected = [
        "services/mail/api 1",
        "services/pay 1",
        "services/pay/api 2",
        "web 1",
        "No project 4",
    ];

    assert_eq!(headings(&repo, &["--group-by", "project"]), expected);
    let run = repo.run_in("services/pay", &["list", "--group-by", "project,marker"]);
    assert!(
        run.stdout.starts_with("services/pay · TODO 1\n\n"),
        "{}{}",
        run.stdout,
        run.stderr
    );
}

#[test]
fn without_projects_everything_stands_under_no_project() {
    let repo = Repo::new("list-no-projects");
    repo.file("services/a.rs", "// TODO: x\n");

    assert_eq!(
        headings(&repo, &["--group-by", "project"]),
        ["No project 1"]
    );
}

#[test]
fn projects_of_several_repos_keep_their_repo_in_the_heading() {
    let repo = Repo::new("list-projects-repos");
    for name in ["one", "two"] {
        repo.file(&format!("{name}/.git/HEAD"), "")
            .file(&format!("{name}/nondum.toml"), "projects = [\"apps/*\"]\n")
            .file(&format!("{name}/apps/shop/a.rs"), "// TODO: x\n");
    }

    assert_eq!(
        headings(&repo, &["one", "two", "--group-by", "project"]),
        ["one/apps/shop 1", "two/apps/shop 1"]
    );
    let run = repo.run_in(
        "one/apps/shop",
        &["list", ".", "../../../two", "--group-by", "project"],
    );
    assert!(
        run.stdout.starts_with(". 1\n\n")
            && run.stdout.contains("\n\n\n../../../two/apps/shop 1\n\n"),
        "{}{}",
        run.stdout,
        run.stderr
    );
}

#[test]
fn a_grouping_named_twice_cannot_run() {
    let repo = Repo::new("list-by-twice");

    for args in [
        &["--group-by", "marker,owner,marker"][..],
        &["--group-by", "marker", "--group-by", "owner"],
    ] {
        let run = repo.run(&[&["list"], args].concat());

        assert_eq!(run.code, 2, "{args:?}: {}", run.stdout);
        assert!(run.stderr.contains("--group-by"), "{}", run.stderr);
    }
}

#[test]
fn groups_by_owner_put_markers_without_one_last() {
    assert_eq!(
        grouped("owner"),
        groups(&[
            ("ana 1", &[ready()]),
            ("bo 1", &[overdue()]),
            ("No owner 2", &[wrong(), deferred()]),
        ])
    );
}

#[test]
fn groups_by_file_stand_by_path() {
    assert_eq!(
        grouped("file"),
        groups(&[
            ("a.rs 1", &[ready()]),
            ("b.rs 3", &[wrong(), overdue(), deferred()]),
        ])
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
