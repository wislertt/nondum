mod common;

use common::{Repo, TODAY};
use rstest::{Context, rstest};

const CODE: &str = "\
// TODO(ana, 2027-01-01): late
// TODO(bo, 2027-02-20): ready
// HACK: loose
// TODO(2027-05-01): later
// more about it
// TODO(2027-01-01) wrong
";

const VIEWS: &str = "\
default_view = \"daily\"

[views.daily]
status = [\"overdue\", \"ready\"]

[views.mine]
owner = [\"ana\"]
no_owner = true
body = true
group_by = [\"marker\", \"owner\"]

[views.hacks]
marker = [\"HACK\"]
";

fn repo(name: &str) -> Repo {
    let repo = Repo::new(name);
    repo.file("nondum.toml", VIEWS).file("a.rs", CODE);
    repo
}

fn list(repo: &Repo, args: &[&str]) -> String {
    let run = repo.run(&[&["list", "--today", TODAY], args].concat());
    assert_eq!(run.code, 0, "{args:?}: {}", run.stderr);
    run.stdout
}

fn titles(text: &str) -> Vec<&str> {
    let mut titles: Vec<&str> = ["late", "ready", "loose", "later", "wrong"]
        .into_iter()
        .filter(|title| {
            text.contains(&format!("  {title}  ")) || text.contains(&format!("{title}  "))
        })
        .collect();
    titles.sort_unstable();
    titles
}

fn hidden(text: &str) -> Option<&str> {
    text.lines()
        .last()
        .filter(|line| line.contains("--no-view"))
}

#[test]
fn a_default_view_narrows_the_list_and_says_what_it_hides() {
    let repo = repo("view-default");

    let text = list(&repo, &[]);

    assert_eq!(titles(&text), ["late", "ready", "wrong"]);
    assert!(
        text.ends_with(
            "\n3 markers: 1 syntax error, 1 overdue, 1 ready. Files checked: 2.\n\
             What is wrong with the syntax: nondum lint\n\
             Hidden by the view daily: 2 markers. To show them: --no-view\n"
        ),
        "{text}"
    );
    assert_eq!(titles(&list(&repo, &["--view", "daily"])), titles(&text));
}

#[test]
fn a_default_view_that_hides_one_marker_says_it() {
    let repo = repo("view-default-one");
    repo.file("a.rs", "// HACK: loose\n");

    assert_eq!(
        hidden(&list(&repo, &[])),
        Some("Hidden by the view daily: 1 marker. To show it: --no-view")
    );
}

#[test]
fn no_view_gives_the_plain_list() {
    let repo = repo("view-none");

    let text = list(&repo, &["--no-view"]);

    assert_eq!(titles(&text), ["late", "later", "loose", "ready", "wrong"]);
    assert_eq!(hidden(&text), None);
    repo.file("nondum.toml", "");
    assert_eq!(list(&repo, &[]), text);
    assert_eq!(list(&repo, &["--no-view"]), text);
}

#[test]
fn a_view_holds_the_options_of_a_list() {
    let repo = repo("view-all-keys");
    let flags = [
        "--owner",
        "ana",
        "--no-owner",
        "--body",
        "--group-by",
        "marker,owner",
    ];

    let text = list(&repo, &["--view", "mine"]);
    let typed = list(&repo, &[&["--no-view"], &flags[..]].concat());

    assert_eq!(
        text,
        typed
            + "Hidden by the view mine: 1 marker. To show it, replace --view mine with: --no-view\n"
    );
}

#[test]
fn a_typed_flag_replaces_the_same_key() {
    let repo = repo("view-typed");

    for (args, expected) in [
        (&["--status", "deferred"][..], &["later"][..]),
        (&["--view", "mine", "--owner", "bo"], &["ready"]),
        (
            &["--view", "mine", "--no-owner"],
            &["later", "loose", "wrong"],
        ),
        (
            &["--view", "hacks", "--marker", "TODO", "--due"],
            &["late", "ready", "wrong"],
        ),
    ] {
        let text = list(&repo, args);
        assert_eq!(titles(&text), expected, "{args:?}: {text}");
        assert_eq!(hidden(&text), None, "{args:?}");
    }
    let text = list(&repo, &["--view", "mine", "--group-by", "file"]);
    assert!(text.starts_with("a.rs 4\n\n"), "{text}");
}

#[test]
fn the_hidden_line_leaves_out_what_typed_flags_hide() {
    let repo = repo("view-hidden");

    let text = list(&repo, &["--no-owner"]);

    assert_eq!(titles(&text), ["wrong"]);
    assert_eq!(
        hidden(&text),
        Some("Hidden by the view daily: 2 markers. To show them: --no-view")
    );
    assert_eq!(hidden(&list(&repo, &["--owner", "ana"])), None);
}

#[test]
fn a_default_view_never_narrows_a_check_or_json() {
    let repo = repo("view-check");
    let plain = Repo::new("view-check-plain");
    plain.file("nondum.toml", "").file("a.rs", CODE);

    for args in [
        &["--check"][..],
        &["--format", "json"],
        &["--check", "--format", "json"],
        &["--check", "--format", "github"],
    ] {
        let args = [&["list", "--today", TODAY], args].concat();
        let (with, without) = (repo.run(&args), plain.run(&args));
        assert_eq!(with.stdout, without.stdout, "{args:?}");
        assert_eq!(with.code, without.code, "{args:?}");
    }
}

#[test]
fn a_typed_view_narrows_a_check_and_json_too() {
    let repo = repo("view-check-typed");
    let run = |args: &[&str]| repo.run(&[&["list", "--today", TODAY, "--view"], args].concat());

    let check = run(&["hacks", "--check"]);
    assert_eq!(check.code, 0, "{}", check.stdout);
    assert!(
        check.stdout.ends_with(
            "\n1 info (unscheduled). Files checked: 2.\n\
             Hidden by the view hacks: 4 markers. To show them, replace --view hacks with: --no-view\n"
        ),
        "{}",
        check.stdout
    );
    let json = run(&["mine", "--format", "json"]);
    let json: serde_json::Value = serde_json::from_str(&json.stdout).expect(&json.stderr);
    assert_eq!(json["markers"].as_array().unwrap().len(), 4);
    let issue = run(&["mine", "--check", "--format", "github"]);
    assert!(issue.stdout.contains("late"), "{}", issue.stderr);
    assert!(!issue.stdout.contains("`ready`"), "{}", issue.stdout);

    for flag in [&["--body"][..], &["--group-by", "owner"]] {
        let run = run(&[&["mine", "--format", "json"], flag].concat());
        assert_eq!(run.code, 2, "{flag:?}");
        assert!(run.stderr.contains(flag[0]), "{}", run.stderr);
    }
}

#[test]
fn a_wrong_choice_of_view_cannot_run() {
    let repo = repo("view-wrong-choice");

    let both = repo.run(&["list", "--view", "daily", "--no-view"]);
    assert_eq!(both.code, 2);
    assert!(both.stderr.contains("--no-view"), "{}", both.stderr);

    let unknown = repo.run(&["list", "--view", "weekly"]);
    assert_eq!(unknown.code, 2);
    assert!(
        unknown
            .stderr
            .contains("no view `weekly`; the views are `daily`, `mine`, `hacks`"),
        "{}",
        unknown.stderr
    );

    repo.file("nondum.toml", "");
    let none = repo.run(&["list", "--view", "weekly"]);
    assert_eq!(none.code, 2);
    assert!(
        none.stderr.contains("no view `weekly`; no view is set up"),
        "{}",
        none.stderr
    );
}

#[test]
fn several_configs_in_one_run_use_no_view() {
    let repo = Repo::new("view-several");
    for name in ["one", "two"] {
        repo.file(&format!("{name}/.git/HEAD"), "")
            .file(&format!("{name}/nondum.toml"), VIEWS)
            .file(&format!("{name}/a.rs"), "// HACK: loose\n");
    }
    repo.file("three/.git/HEAD", "")
        .file("three/a.rs", "// HACK: loose\n");

    for paths in [["one", "two"], ["one", "three"]] {
        let text = list(&repo, &paths);
        assert!(text.contains("\n2 markers: "), "{paths:?}: {text}");
        assert_eq!(hidden(&text), None);

        let run = repo.run(&[&["list", "--view", "daily"], &paths[..]].concat());
        assert_eq!(run.code, 2, "{paths:?}: {}", run.stdout);
        assert!(run.stderr.contains("`nondum.toml`"), "{}", run.stderr);
    }
    assert!(list(&repo, &["one", "one/a.rs"]).contains("view daily: 1 marker."));
}

#[rstest]
#[case("default_view = \"weekly\"\n[views.daily]", &["no view `weekly`", "`daily`"])]
#[case("default_view = \"weekly\"", &["no view `weekly`; no view is set up"])]
#[case("[views.daily]\ndue = true", &["`due`", "`status`", "`group_by`"])]
#[case("[views.daily]\nstatus = [\"late\"]", &["late", "`syntax-error`", "`deferred`"])]
#[case("[views.daily]\ngroup_by = [\"team\"]", &["team", "`project`", "`owner`"])]
#[case("[views.daily]\ngroup_by = [\"owner\", \"owner\"]", &["[views.daily]", "group_by", "`owner` twice"])]
#[case("[views.daily]\nmarker = [\"NOTE\"]", &["[views.daily]", "`NOTE`", "`TODO`, `FIXME`, `HACK`, `XXX`"])]
#[case("[views.daily]\nowner = [\"a b\"]", &["[views.daily]", "`a b` is not an owner name"])]
#[case("[views.daily]\nowner = \"ana\"", &["owner = ", "a sequence"])]
#[case("[views.daily]\nbody = \"yes\"", &["body = ", "a boolean"])]
fn a_wrong_view_in_the_config_cannot_run(
    #[context] context: Context,
    #[case] config: &str,
    #[case] says: &[&str],
) {
    let repo = Repo::new(&format!("view-wrong-{}", context.case.unwrap()));
    repo.file("nondum.toml", config);

    for command in [&["lint"][..], &["list"], &["list", "--no-view"]] {
        let run = repo.run(command);

        assert_eq!(run.code, 2, "{command:?}: {}", run.stdout);
        for part in says {
            assert!(run.stderr.contains(part), "{part}: {}", run.stderr);
        }
    }
}
