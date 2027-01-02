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
    assert_eq!(run.stdout, "No problems. Files checked: 1.\n");
}

#[test]
fn wrong_syntax_shows_its_level_message_place_and_the_totals() {
    let repo = Repo::new("lint-wrong");
    repo.file("src/a.rs", "fn main() {}\n// TODO fix this\n");
    repo.file("notes.md", "<!-- TODO.md lists the rest -->\n");

    let run = repo.run(&["lint"]);

    let head = |title: &str| {
        let left = format!("● error  TODO  {title}");
        let space = 80 - left.chars().count();
        format!("{left}{:>space$}\n", "syntax error")
    };
    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        [
            head(".md lists the rest"),
            "         no `:` before the title\n         notes.md:1\n\n".to_string(),
            head("fix this"),
            "         no `:` before the title\n         src/a.rs:2\n\n".to_string(),
            "2 errors, 0 warnings, 0 info. Files checked: 2.\n".to_string(),
        ]
        .concat()
    );
}

#[test]
fn a_marker_word_in_the_wrong_case_says_what_to_write() {
    let repo = Repo::new("lint-case");
    repo.file("a.rs", "// todo: drop the old flag\n")
        .file("b.rs", "// Todo later\nlet s = \"// todo: no comment\";\n");

    let run = repo.run(&["lint"]);

    assert_eq!(run.code, 1, "{}", run.stderr);
    assert!(
        run.stdout.starts_with("● error  TODO  drop the old flag "),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout.ends_with(
            "\n         write `TODO`, not `todo`\n         a.rs:1\n\n\
             1 error, 0 warnings, 0 info. Files checked: 2.\n"
        ),
        "{}",
        run.stdout
    );
    assert_eq!(repo.run(&["lint", "--syntax", "warn"]).code, 0);
}

#[test]
fn a_lowered_syntax_level_only_warns() {
    let repo = Repo::new("lint-syntax-warn");
    repo.file("a.py", "# TODO fix this\n");

    let run = repo.run(&["lint", "--syntax", "warn"]);

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert!(run.stdout.starts_with("● warn   TODO  "), "{}", run.stdout);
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
