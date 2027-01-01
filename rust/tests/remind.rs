//! The script of the shared remind workflow, with a fake `gh` and the real `nondum`.
#![cfg(unix)]

mod common;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{Repo, Run};
use rstest::rstest;
use serde_json::{Value, json};

const OVERDUE: &str = "// TODO(2020-01-01, due=2020-01-02): drop the old flag\n";

const BOT: &str = "github-actions[bot]";

/// An issue the workflow made in an earlier run.
fn ours(number: u32) -> Value {
    json!({
        "number": number,
        "state": "open",
        "title": "Markers that are ready or overdue",
        "user": { "login": BOT },
        "body": "<!-- nondum shared-remind -->\nold text\n",
    })
}

fn with(mut issue: Value, key: &str, value: Value) -> Value {
    issue[key] = value;
    issue
}

struct Remind {
    repo: Repo,
}

impl Remind {
    /// `name` must be unique.
    fn new(name: &str, issues: Value) -> Self {
        let remind = Self {
            repo: Repo::new(name),
        };
        fs::write(remind.store(), issues.to_string()).unwrap();
        remind
    }

    fn store(&self) -> PathBuf {
        self.repo.root.join(".git/issues.json")
    }

    fn issues(&self) -> Vec<Value> {
        serde_json::from_str(&fs::read_to_string(self.store()).unwrap()).unwrap()
    }

    fn run(&self, strict: &str) -> Run {
        self.run_with(strict, &[])
    }

    fn run_with(&self, strict: &str, extra: &[(&str, &str)]) -> Run {
        let package = Path::new(env!("CARGO_MANIFEST_DIR"));
        let nondum = Path::new(env!("CARGO_BIN_EXE_nondum")).parent().unwrap();
        let mut path = vec![package.join("tests/fake-gh"), nondum.to_path_buf()];
        path.extend(env::split_paths(&env::var_os("PATH").unwrap()));
        let output = Command::new("bash")
            .arg(package.join("../.github/actions/remind/remind.sh"))
            .current_dir(&self.repo.root)
            .env("PATH", env::join_paths(path).unwrap())
            .env("FAKE_ISSUES", self.store())
            .env("GITHUB_REPOSITORY", "ana-example/app")
            .env("STRICT", strict)
            .env_remove("CLICOLOR_FORCE")
            .env("NO_COLOR", "1")
            .envs(extra.iter().copied())
            .output()
            .expect("run remind.sh");
        Run {
            code: output.status.code().expect("exit code"),
            stdout: String::from_utf8(output.stdout).unwrap(),
            stderr: String::from_utf8(output.stderr).unwrap(),
        }
    }
}

#[test]
fn no_issue_and_a_marker_opens_one_with_the_text_of_check() {
    let remind = Remind::new("remind-open", json!([]));
    remind.repo.file("a.rs", OVERDUE);

    let run = remind.run("false");

    assert_eq!(run.code, 0, "{}", run.stderr);
    let issues = remind.issues();
    assert_eq!(issues.len(), 1);
    assert_eq!(issues[0]["state"], "open");
    assert_eq!(issues[0]["title"], "Markers that are ready or overdue");
    assert_eq!(
        issues[0]["body"],
        "<!-- nondum shared-remind -->\n\
         ### Overdue\n\
         \n\
         - `a.rs:1` TODO, due 2020-01-02: `drop the old flag`\n"
    );
}

#[test]
fn an_issue_and_a_marker_updates_its_text() {
    let remind = Remind::new("remind-update", json!([ours(7)]));
    remind.repo.file("a.rs", OVERDUE);

    let run = remind.run("false");

    assert_eq!(run.code, 0, "{}", run.stderr);
    let body = "<!-- nondum shared-remind -->\n\
                ### Overdue\n\
                \n\
                - `a.rs:1` TODO, due 2020-01-02: `drop the old flag`\n";
    assert_eq!(remind.issues(), [with(ours(7), "body", json!(body))]);
}

#[test]
fn an_issue_and_no_marker_closes_it() {
    let remind = Remind::new("remind-close", json!([ours(7)]));
    remind.repo.file("a.rs", "// TODO(2999-01-01): later\n");

    let run = remind.run("true");

    assert_eq!(run.code, 0, "{}", run.stderr);
    let closed = with(ours(7), "state", json!("closed"));
    assert_eq!(
        remind.issues(),
        [with(closed, "state_reason", json!("completed"))]
    );
}

#[test]
fn no_issue_and_no_marker_does_nothing() {
    let remind = Remind::new("remind-nothing", json!([]));

    let run = remind.run("false");

    assert_eq!(run.code, 0, "{}", run.stderr);
    assert_eq!(remind.issues(), [] as [Value; 0]);
}

#[test]
fn of_two_issues_it_keeps_the_oldest_and_closes_the_other() {
    let remind = Remind::new("remind-two", json!([ours(9), ours(7)]));
    remind.repo.file("a.rs", OVERDUE);

    let run = remind.run("false");

    assert_eq!(run.code, 0, "{}", run.stderr);
    let issues = remind.issues();
    assert_eq!(issues.len(), 2);
    let closed = with(ours(9), "state", json!("closed"));
    assert_eq!(
        issues[0],
        with(closed, "state_reason", json!("not_planned"))
    );
    assert_eq!(issues[1]["state"], "open");
    assert!(issues[1]["body"].as_str().unwrap().contains("### Overdue"));
}

#[test]
fn two_issues_and_no_marker_closes_both() {
    let remind = Remind::new("remind-two-none", json!([ours(9), ours(7)]));

    let run = remind.run("false");

    assert_eq!(run.code, 0, "{}", run.stderr);
    for issue in remind.issues() {
        assert_eq!(issue["state"], "closed");
        assert_eq!(issue["state_reason"], "completed");
    }
}

#[rstest]
#[case::quoted_by_a_person("person", with(ours(3), "user", json!({ "login": "ana-example" })))]
#[case::of_another_workflow("other-bot", with(ours(3), "body", json!("Nightly build failed")))]
#[case::that_quotes_the_mark("quote", with(ours(3), "body", json!("> <!-- nondum shared-remind -->")))]
#[case::without_a_text("empty", with(ours(3), "body", json!(null)))]
#[case::closed("closed", with(ours(3), "state", json!("closed")))]
#[case::pull_request("pull", with(ours(3), "pull_request", json!({})))]
fn an_issue_that_is_not_ours_stays_as_it_is(#[case] name: &str, #[case] other: Value) {
    let others = json!([other]);
    let remind = Remind::new(&format!("remind-other-{name}"), others);

    assert_eq!(remind.run("false").code, 0);
    assert_eq!(remind.issues(), std::slice::from_ref(&other));

    remind.repo.file("a.rs", OVERDUE);
    assert_eq!(remind.run("false").code, 0);

    let issues = remind.issues();
    assert_eq!(issues.len(), 2);
    assert_eq!(issues[0], other);
    assert_eq!(issues[1]["state"], "open");
}

#[test]
fn a_title_with_shell_and_workflow_syntax_stays_text() {
    let remind = Remind::new("remind-syntax", json!([]));
    let title = r#"$(touch hacked) "; touch hacked; ${{ github.token }} \n @ana-example"#;
    remind
        .repo
        .file("a.rs", &format!("// TODO(2020-01-01): {title}\n"));

    let run = remind.run("false");

    assert_eq!(run.code, 0, "{}", run.stderr);
    let body = remind.issues()[0]["body"].as_str().unwrap().to_string();
    assert!(body.contains(&format!("`{title}`")), "{body}");
    assert!(!remind.repo.root.join("hacked").exists());
}

#[test]
fn strict_fails_on_an_overdue_marker_after_the_update() {
    let remind = Remind::new("remind-strict", json!([ours(7)]));
    remind.repo.file("a.rs", OVERDUE);

    let run = remind.run("true");

    assert_eq!(run.code, 1);
    assert!(run.stderr.contains("A marker is overdue"), "{}", run.stdout);
    let body = remind.issues()[0]["body"].as_str().unwrap().to_string();
    assert!(body.contains("drop the old flag"), "{body}");
}

#[rstest]
#[case::ready(
    "ready",
    "[levels]\nready = \"error\"\n",
    "// TODO(2020-01-01, due=2999-01-01): x\n"
)]
#[case::wrong_syntax("syntax", "", "// TODO drop it\n")]
#[case::unscheduled("unscheduled", "[levels]\nunscheduled = \"error\"\n", "// TODO: x\n")]
#[case::overdue_lowered("lowered", "[levels]\noverdue = \"warn\"\n", OVERDUE)]
fn strict_stays_green_on_any_other_finding(
    #[case] name: &str,
    #[case] config: &str,
    #[case] source: &str,
) {
    let remind = Remind::new(&format!("remind-green-{name}"), json!([]));
    remind.repo.file("nondum.toml", config).file("a.rs", source);

    let run = remind.run("true");

    assert_eq!(run.code, 0, "{}{}", run.stdout, run.stderr);
}

#[rstest]
fn a_broken_config_fails_and_leaves_the_issue(#[values("true", "false")] strict: &str) {
    let remind = Remind::new(&format!("remind-config-{strict}"), json!([ours(7)]));
    remind.repo.file("nondum.toml", "unknown = 1\n");

    let run = remind.run(strict);

    assert_eq!(run.code, 1);
    assert!(
        run.stderr.contains("nondum list --check could not run"),
        "{}",
        run.stdout
    );
    assert!(run.stderr.contains("unknown"), "{}", run.stderr);
    assert_eq!(remind.issues(), [ours(7)]);
}

#[rstest]
fn a_failing_github_fails_the_job(#[values("true", "false")] strict: &str) {
    let remind = Remind::new(&format!("remind-down-{strict}"), json!([]));
    remind.repo.file("a.rs", OVERDUE);

    let run = remind.run_with(strict, &[("FAKE_GH_DOWN", "1")]);

    assert_ne!(run.code, 0);
    assert!(run.stderr.contains("HTTP 503"), "{}", run.stderr);
    assert!(
        !run.stderr.contains("A marker is overdue"),
        "{}",
        run.stdout
    );
}

#[rstest]
fn a_list_of_issues_that_breaks_off_fails_and_writes_nothing(
    #[values("true", "false")] strict: &str,
) {
    let person = with(ours(3), "user", json!({ "login": "ana-example" }));
    let issues = json!([person, ours(7)]);
    let remind = Remind::new(&format!("remind-cut-{strict}"), issues.clone());
    remind.repo.file("a.rs", OVERDUE);

    let run = remind.run_with(strict, &[("FAKE_LIST_CUT", "1")]);

    assert_eq!(json!(remind.issues()), issues);
    assert_ne!(run.code, 0);
    assert!(run.stderr.contains("HTTP 502"), "{}", run.stderr);
}

#[test]
fn a_strict_that_is_neither_true_nor_false_fails() {
    let remind = Remind::new("remind-strict-typo", json!([ours(7)]));

    let run = remind.run("yes");

    assert_eq!(run.code, 1);
    assert_eq!(remind.issues(), [ours(7)]);
}
