mod common;

use common::Repo;

#[test]
fn no_arguments_print_the_help() {
    let run = Repo::new("help").run(&[]);

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.contains("Usage: nondum"), "{}", run.stdout);
}

#[test]
fn a_clean_folder_exits_0() {
    let repo = Repo::new("lint-clean");
    repo.file(
        "a.rs",
        "// TODO(2020-01-01): an old one has the right syntax\n",
    );

    let run = repo.run(&["lint"]);

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "0 errors, 0 warnings, 0 info. Files checked: 1.\n"
    );
}

#[test]
fn wrong_syntax_is_an_error_at_its_line() {
    let repo = Repo::new("lint-wrong");
    repo.file("src/a.rs", "fn main() {}\n// TODO fix this\n");
    repo.file("notes.md", "<!-- TODO.md lists the rest -->\n");

    let run = repo.run(&["lint"]);

    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "notes.md:1: error: TODO: no `:` before the title\n\
         src/a.rs:2: error: TODO: no `:` before the title\n\
         \n\
         2 errors, 0 warnings, 0 info. Files checked: 2.\n"
    );
}

#[test]
fn a_lowered_syntax_level_only_warns() {
    let repo = Repo::new("lint-syntax-warn");
    repo.file("a.py", "# TODO fix this\n");

    let run = repo.run(&["lint", "--syntax", "warn"]);

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.starts_with("a.py:1: warn: "), "{}", run.stdout);
}

#[test]
fn a_path_that_is_not_there_cannot_run() {
    let run = Repo::new("lint-missing").run(&["lint", "nowhere"]);

    assert_eq!(run.code, 2);
    assert!(run.stderr.contains("nowhere"), "{}", run.stderr);
    assert_eq!(run.stdout, "");
}

#[test]
fn an_unknown_flag_cannot_run() {
    let run = Repo::new("lint-flag").run(&["lint", "--nope"]);

    assert_eq!(run.code, 2);
}
