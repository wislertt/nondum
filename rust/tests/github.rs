mod common;

use common::{Repo, Run, TODAY};
use rstest::{Context, rstest};

fn issue(repo: &Repo) -> Run {
    repo.run(&["list", "--check", "--today", TODAY, "--format", "github"])
}

const OWNERS: &str = "[owners]\nana = { github = \"ana-hub\" }\n";

#[test]
fn it_lists_overdue_and_ready_and_tags_only_a_listed_owner_who_is_overdue() {
    let repo = Repo::new("github-text");
    repo.file("nondum.toml", OWNERS).file(
        "a.rs",
        "// TODO(ana, 2027-01-01): late\n\
         // TODO(bo, 2027-01-01): late too\n\
         // TODO(ana, 2027-02-25): ready\n\
         // TODO(ana, 2027-06-01): later\n\
         // TODO(ana): no date\n",
    );

    let run = issue(&repo);

    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        run.stdout,
        "### Overdue\n\
         \n\
         - `a.rs:1` TODO (`ana`), due 2027-01-15: `late` @ana-hub\n\
         - `a.rs:2` TODO (`bo`), due 2027-01-15: `late too`\n\
         \n\
         ### Ready\n\
         \n\
         - `a.rs:3` TODO (`ana`), ready since 2027-02-25: `ready`\n"
    );
}

#[test]
fn wrong_syntax_is_listed_so_a_mistyped_date_still_reminds() {
    let repo = Repo::new("github-syntax");
    repo.file("a.rs", "// TODO(2027-13-01): typo\n");

    assert_eq!(
        issue(&repo).stdout,
        "### Syntax errors\n\n- `a.rs:1` ``TODO: `2027-13-01` is not a date (YYYY-MM-DD)``\n"
    );
}

#[rstest]
#[case::syntax(
    "// TODO(2027-13-01): ship it\n",
    "TODO: `2027-13-01` is not a date (YYYY-MM-DD)"
)]
#[case::forbidden("// XXX(2027-13-01): ship it\n", "XXX: forbidden word")]
fn a_mistyped_date_is_listed_at_any_level(
    #[context] context: Context,
    #[values("info", "warn")] level: &str,
    #[case] code: &str,
    #[case] shown: &str,
) {
    let repo = Repo::new(&format!(
        "github-date-{}-{level}",
        context.description.unwrap()
    ));
    let config = format!("forbidden = [\"XXX\"]\n[levels]\nsyntax = \"{level}\"\n");
    repo.file("nondum.toml", &config).file("a.rs", code);

    let run = issue(&repo);

    assert_eq!(run.code, 0, "{}", run.stderr);
    let lines: Vec<&str> = run.stdout.lines().skip(2).collect();
    assert_eq!(lines.len(), 1, "{}", run.stdout);
    assert!(lines[0].contains(shown), "{}", run.stdout);
}

#[test]
fn nothing_to_remind_of_prints_nothing() {
    let repo = Repo::new("github-empty");
    repo.file("a.rs", "// TODO: no date\n// TODO(2027-06-01): later\n");

    let run = issue(&repo);

    assert_eq!((run.code, run.stdout.as_str()), (0, ""));
}

#[rstest]
#[case::mention("ping @octocat", "`ping @octocat`")]
#[case::html("<img src=x> <!-- hide", "`<img src=x> <!-- hide`")]
#[case::link("[click](https://example.com)", "`[click](https://example.com)`")]
#[case::backtick("a ` then @octocat", "``a ` then @octocat``")]
#[case::backticks("``` @octocat ```end", "```` ``` @octocat ```end ````")]
#[case::line_break("one\r- @octocat\u{2028}two", "`one - @octocat two`")]
fn a_title_stays_plain_text(#[context] context: Context, #[case] title: &str, #[case] shown: &str) {
    let repo = Repo::new(&format!("github-escape-{}", context.description.unwrap()));
    repo.file("a.rs", &format!("// TODO(2027-01-01): {title}\n"));

    let line = issue(&repo).stdout.lines().nth(2).unwrap().to_string();
    let written = line.split_once(": ").unwrap().1;

    assert_eq!(written, shown);
}

#[test]
fn a_long_list_is_cut_to_fit_in_one_issue() {
    let repo = Repo::new("github-long");
    let code = format!("// TODO(2027-01-01): {}\n\n", "x".repeat(500)).repeat(400);
    repo.file("a.rs", &code);

    let text = issue(&repo).stdout;

    assert!(text.len() < 65_536, "{}", text.len());
    let shown = text.matches("- `a.rs:").count();
    assert!(
        text.ends_with(&format!(
            "\nNot shown, to fit in one issue: {}.\n",
            400 - shown
        )),
        "{}",
        &text[text.len() - 200..]
    );
    assert!(text.contains(&format!("`{}...`", "x".repeat(200))));
}
