mod common;

use common::{Repo, TODAY};
use serde_json::{Value, json};

fn parsed(text: &str) -> Value {
    serde_json::from_str(text).expect("JSON")
}

#[test]
fn every_key_is_always_there() {
    let repo = Repo::new("json-shape");
    repo.file(
        "src/a.rs",
        "// TODO(ana, 2027-01-01): see https://example.com/1.\n// more\n\n// TODO:\n",
    );

    let run = repo.run(&["list", "--check", "--today", TODAY, "--format", "json"]);

    assert_eq!(run.code, 1, "{}", run.stderr);
    assert_eq!(
        parsed(&run.stdout),
        json!({
            "version": 1,
            "today": TODAY,
            "markers": [
                {
                    "path": "src/a.rs",
                    "line": 1,
                    "end_line": 2,
                    "marker": "TODO",
                    "owner": "ana",
                    "defer": "2027-01-01",
                    "due": "2027-01-15",
                    "title": "see https://example.com/1.",
                    "body": "more",
                    "links": ["https://example.com/1"]
                },
                {
                    "path": "src/a.rs",
                    "line": 4,
                    "end_line": 4,
                    "marker": "TODO",
                    "owner": null,
                    "defer": null,
                    "due": null,
                    "title": null,
                    "body": null,
                    "links": []
                }
            ],
            "problems": [
                {
                    "path": "src/a.rs",
                    "line": 1,
                    "level": "error",
                    "message": "TODO: overdue, due 2027-01-15: see https://example.com/1."
                },
                {
                    "path": "src/a.rs",
                    "line": 4,
                    "level": "error",
                    "message": "TODO: the title is missing"
                },
                {
                    "path": "src/a.rs",
                    "line": 4,
                    "level": "info",
                    "message": "TODO: unscheduled"
                }
            ]
        })
    );
}

#[test]
fn lint_and_list_give_the_same_object() {
    let repo = Repo::new("json-others");
    repo.file("a.rs", "// TODO(2000-01-01): old\n");

    for command in ["lint", "list"] {
        let run = repo.run(&[command, "--today", TODAY, "--format", "json"]);
        let json = parsed(&run.stdout);

        assert_eq!(run.code, 0, "{}", run.stderr);
        assert_eq!(json["markers"][0]["title"], "old");
        assert_eq!(json["problems"], json!([]));
        assert_eq!(json.as_object().unwrap().len(), 4);
    }
}

#[test]
fn paths_start_from_the_current_folder() {
    let repo = Repo::new("json-paths");
    repo.file("one/a.rs", "// TODO: a\n")
        .file("two/b.rs", "// TODO: b\n");

    let run = repo.run_in("one", &["list", ".", "../two", "--format", "json"]);
    let json = parsed(&run.stdout);

    assert_eq!(json["markers"][0]["path"], "../two/b.rs");
    assert_eq!(json["markers"][1]["path"], "a.rs");
}
