mod common;

use common::{Repo, TODAY};
use rstest::{Context, rstest};

#[test]
fn without_a_config_four_words_are_markers_and_nothing_is_demanded() {
    let repo = Repo::new("config-none");
    repo.file(
        "a.rs",
        "// TODO: a\n\n// FIXME: b\n\n// HACK: c\n\n// XXX: d\n\n// WAITING: e\n",
    );

    let run = repo.run(&["list"]);

    for word in ["TODO", "FIXME", "HACK", "XXX"] {
        assert!(run.stdout.contains(word), "{}", run.stdout);
    }
    assert!(!run.stdout.contains("WAITING"), "{}", run.stdout);
    assert_eq!(repo.run(&["lint"]).code, 0);
}

fn wrong(what: &str, messages: &str, line: usize) -> String {
    let left = format!("● error  {what}");
    let space = 80 - left.chars().count();
    format!(
        "{left}{:>space$}\n         {messages}\n         a.rs:{line}\n\n",
        "syntax error"
    )
}

#[test]
fn forbidden_words_and_required_fields_are_errors() {
    let repo = Repo::new("config-rules");
    repo.file(
        "nondum.toml",
        r#"forbidden = ["FIXME"]
[markers.TODO]
require = ["owner", "due"]
[markers.WAITING]
require = ["defer", "link"]
"#,
    )
    .file(
        "a.rs",
        "// FIXME broken\n\n// WAITING: on them\n\n// WAITING(2027-01-01): on them\n// https://example.com/1\n\n// TODO: x\n",
    );

    let run = repo.run(&["lint"]);

    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        [
            wrong("FIXME  broken", "forbidden word", 1),
            wrong(
                "WAITING  on them",
                "a defer date is required\n         a link is required",
                3
            ),
            wrong(
                "TODO  x",
                "an owner is required\n         a due date is required",
                8
            ),
            "3 errors, 0 warnings, 0 info. Files checked: 2.\n".to_string(),
        ]
        .concat()
    );
}

#[test]
fn a_forbidden_word_in_the_wrong_case_is_still_forbidden() {
    let repo = Repo::new("config-forbidden-case");
    repo.file("nondum.toml", "forbidden = [\"FIXME\"]\n").file(
        "a.rs",
        "// fixme: lower\n// Fixme(ana): mixed\n// fixme in prose\n",
    );

    let run = repo.run(&["lint", "--format", "json"]);

    let json: serde_json::Value = serde_json::from_str(&run.stdout).expect(&run.stderr);
    let problems: Vec<_> = json["problems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            (
                one["line"].as_u64().unwrap(),
                one["message"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        problems,
        [(1, "FIXME: forbidden word"), (2, "FIXME: forbidden word")]
    );
    assert_eq!(run.code, 1);
}

#[test]
fn a_forbidden_default_word_needs_no_markers_table() {
    let repo = Repo::new("config-forbid-default");
    repo.file("nondum.toml", "forbidden = [\"XXX\"]\n")
        .file("a.rs", "// XXX: no\n");

    let run = repo.run(&["lint"]);

    assert_eq!(run.code, 1, "{}{}", run.stdout, run.stderr);
    assert!(
        run.stdout.starts_with("● error  XXX  no "),
        "{}",
        run.stdout
    );
    assert!(
        run.stdout.contains("         forbidden word\n"),
        "{}",
        run.stdout
    );
}

#[test]
fn a_marker_sets_its_own_due_date() {
    let repo = Repo::new("config-due");
    repo.file(
        "nondum.toml",
        "due_days = 3\n[markers.TODO]\n[markers.SOMEDAY]\ndue_days = false\n[markers.WAITING]\ndue_days = 90\n",
    )
    .file(
        "a.rs",
        "// TODO(2027-01-01): a\n\n// SOMEDAY(2027-01-01): b\n\n// WAITING(2027-01-01): c\n\n// FIXME: not a marker here\n",
    );

    let run = repo.run(&["list", "--check", "--today", TODAY, "--format", "json"]);
    let json: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let due: Vec<_> = json["markers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|marker| marker["due"].clone())
        .collect();

    assert_eq!(
        due,
        [
            serde_json::json!("2027-01-04"),
            serde_json::Value::Null,
            serde_json::json!("2027-04-01")
        ]
    );
}

#[test]
fn without_due_days_a_written_due_date_still_warns_before_it() {
    let repo = Repo::new("config-due-off");
    let code = "// TODO(2027-01-01): a\n// TODO(due=2027-03-10): b\n// NOTE(due=2027-03-10): c\n";
    let states = |config: &str| -> Vec<String> {
        repo.file("nondum.toml", config).file("a.rs", code);
        let run = repo.run(&["list", "--today", TODAY]);
        assert_eq!(run.code, 0, "{config}: {}", run.stderr);
        let mut lines: Vec<String> = run
            .stdout
            .lines()
            .filter(|line| line.starts_with(['●', '○']))
            .map(|line| {
                line.split_whitespace()
                    .skip(2)
                    .collect::<Vec<_>>()
                    .join(" ")
            })
            .collect();
        lines.sort();
        lines
    };

    assert_eq!(
        states("due_days = false\n[markers.TODO]\n[markers.NOTE]\ndue_days = 5\n"),
        ["a ready for 59 days", "b 9 days left", "c in 4 days"]
    );
    assert_eq!(
        states("due_days = 3\n[markers.TODO]\ndue_days = false\n[markers.NOTE]\n"),
        ["a ready for 59 days", "b in 6 days", "c in 6 days"]
    );
}

#[test]
fn a_level_comes_from_the_file_and_a_flag_wins() {
    let repo = Repo::new("config-levels");
    repo.file(
        "nondum.toml",
        "[levels]\noverdue = \"warn\"\nsyntax = \"info\"\n",
    )
    .file("a.rs", "// TODO(2020-01-01): old\n// TODO no colon\n");

    assert_eq!(repo.run(&["list", "--check", "--today", TODAY]).code, 0);
    let strict = repo.run(&["list", "--check", "--today", TODAY, "--overdue", "error"]);
    assert_eq!(strict.code, 1, "{}", strict.stdout);
    assert_eq!(repo.run(&["lint", "--syntax", "error"]).code, 1);
}

#[test]
fn a_markers_own_require_takes_the_place_of_the_top_one() {
    let repo = Repo::new("config-require");
    repo.file(
        "nondum.toml",
        r#"require = ["owner"]
[markers.TODO]
[markers.WAITING]
require = ["link"]
[markers.SOMEDAY]
require = []
"#,
    )
    .file("a.rs", "// TODO: x\n\n// WAITING: x\n\n// SOMEDAY: x\n");

    let run = repo.run(&["lint"]);

    assert_eq!(
        run.stdout,
        [
            wrong("TODO  x", "an owner is required", 1),
            wrong("WAITING  x", "a link is required", 3),
            "2 errors, 0 warnings, 0 info. Files checked: 2.\n".to_string(),
        ]
        .concat(),
        "{}",
        run.stderr
    );
}

#[test]
fn a_markers_own_level_beats_the_file_and_a_flag_beats_both() {
    let repo = Repo::new("config-marker-levels");
    repo.file(
        "nondum.toml",
        r#"[levels]
unscheduled = "warn"
[markers.TODO]
[markers.WAITING]
levels = { unscheduled = "error", syntax = "info" }
"#,
    )
    .file("a.rs", "// TODO: x\n\n// WAITING: x\n\n// WAITING x\n");

    let own = repo.run(&["list", "--check", "--today", TODAY]);
    let flag = repo.run(&["list", "--check", "--today", TODAY, "--unscheduled", "info"]);

    assert_eq!(own.code, 1, "{}", own.stderr);
    // The last one is wrong at `info` and unscheduled at `error`.
    let levels: Vec<&str> = own
        .stdout
        .lines()
        .filter_map(|line| line.strip_prefix("● "))
        .map(|line| line.split_whitespace().next().unwrap())
        .collect();
    assert_eq!(levels, ["error", "warn", "error"], "{}", own.stdout);
    assert_eq!(flag.code, 0, "{}", flag.stdout);
}

#[test]
fn the_file_is_found_upwards_from_each_path_to_the_git_root() {
    let repo = Repo::new("config-upwards");
    repo.file("nondum.toml", "forbidden = [\"XXX\"]\n")
        .file("deep/er/a.rs", "// XXX: no\n")
        .file("other/.git/HEAD", "")
        .file("other/b.rs", "// XXX: fine there\n");

    assert_eq!(repo.run(&["lint", "deep/er/a.rs"]).code, 1);
    assert_eq!(repo.run_in("deep/er", &["lint"]).code, 1);
    assert_eq!(repo.run(&["lint", "other"]).code, 0);
}

#[test]
fn a_language_of_your_own_is_read() {
    let repo = Repo::new("config-language");
    repo.file(
        "nondum.toml",
        "[languages.lisp]\nextensions = [\"lisp\"]\nline = [\";\"]\nblock = [[\"#|\", \"|#\"]]\nstrings = ['\"']\n",
    )
    .file("a.lisp", "; TODO: one\n\"; TODO: no\"\n#| TODO: two |#\n");

    let run = repo.run(&["list"]);

    assert!(run.stdout.contains("  a.lisp:1\n"), "{}", run.stdout);
    assert!(run.stdout.contains("  a.lisp:3\n"), "{}", run.stdout);
    assert!(run.stdout.contains("2 markers:"), "{}", run.stdout);
}

#[test]
fn a_github_login_may_hold_an_underscore() {
    let repo = Repo::new("config-login");
    repo.file("nondum.toml", "[owners]\nana = { github = \"ana_corp\" }\n")
        .file("a.rs", "// TODO(ana, 2027-01-01): late\n");

    let run = repo.run(&["list", "--check", "--today", TODAY, "--format", "github"]);

    assert!(run.stdout.contains(" @ana_corp\n"), "{}", run.stderr);
}

#[rstest]
#[case("unknown_top = 1", "unknown_top")]
#[case("[levels]\nlate = \"warn\"", "late")]
#[case("[levels]\noverdue = \"loud\"", "loud")]
#[case("[markers.TODO]\nsoon = true", "soon")]
#[case("[markers.TODO]\ndue = false", "`due_days = false`")]
#[case("due = false", "`due_days = false`")]
#[case("[markers.TODO]\ndue = true", "delete `due = true`")]
#[case("due_days = true", "a number of days, or `false`")]
#[case("[markers.TODO]\ndue_days = -1", "a number of days, or `false`")]
#[case("[markers.TODO]\ndue_days = \"3\"", "a number of days, or `false`")]
#[case("[owners]\nana = { github = \"ana\", slack = \"ana\" }", "slack")]
#[case("[owners]\nana = { github = \"a b\" }", "not a GitHub login")]
#[case(
    "[owners]\n\"Bad Name\" = { github = \"ana\" }",
    "`Bad Name` is not an owner name"
)]
#[case("[owners]\n2ana = { github = \"ana\" }", "`2ana` is not an owner name")]
#[case("[languages.x]\nextensions = [\"x\"]\ncomment = [\"#\"]", "comment")]
#[case(
    "forbidden = [\"TODO\"]\n[markers.TODO]",
    "both a marker and forbidden"
)]
#[case("[markers.todo]", "not a marker word")]
#[case("[require]\nTODO = [\"link\"]", "require")]
#[case("require = [\"title\"]", "title")]
#[case("[markers.TODO]\nrequire = [\"title\"]", "title")]
#[case("[markers.TODO]\nlevels = { late = \"warn\" }", "late")]
#[case("projects = [\"/apps\"]", "`/apps` is not a project folder")]
#[case("projects = [\"apps/../x\"]", "`apps/../x` is not a project folder")]
#[case("projects = [\"./apps\"]", "`./apps` is not a project folder")]
#[case("projects = [\"\"]", "`` is not a project folder")]
#[case("projects = [\"apps/**\"]", "`apps/**` is not a project folder")]
#[case("projects = [\"apps/web-*\"]", "`*` stands for one whole folder name")]
#[case("forbidden = ", "nondum.toml")]
fn a_wrong_config_cannot_run(
    #[context] context: Context,
    #[case] config: &str,
    #[case] says: &str,
) {
    let repo = Repo::new(&format!("config-wrong-{}", context.case.unwrap()));
    repo.file("nondum.toml", config);

    for command in [&["lint"][..], &["list"], &["list", "--check"]] {
        let run = repo.run(command);

        assert_eq!(run.code, 2, "{command:?}: {}", run.stdout);
        assert!(run.stderr.contains(says), "{}", run.stderr);
    }
}
