mod common;

use common::Repo;

fn listed(repo: &Repo, args: &[&str]) -> Vec<String> {
    let run = repo.run(&[&["list", "--format", "json"], args].concat());
    assert_eq!(run.code, 0, "{}", run.stderr);
    let json: serde_json::Value = serde_json::from_str(&run.stdout).unwrap();
    let markers = json["markers"].as_array().unwrap();
    markers
        .iter()
        .map(|marker| marker["path"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn git_ignored_files_are_skipped_and_hidden_ones_read() {
    let repo = Repo::new("files-ignored");
    repo.file(".gitignore", "build/\n*.log.py\n")
        .file(".github/workflows/ci.yml", "# TODO: a\n")
        .file(".git/hooks/pre-commit.sh", "# TODO: inside git\n")
        .file("build/b.py", "# TODO: built\n")
        .file("c.log.py", "# TODO: log\n")
        .file(".ignore", "kept.py\n")
        .file("kept.py", "# TODO: git does not ignore it\n");

    assert_eq!(listed(&repo, &[]), [".github/workflows/ci.yml", "kept.py"]);
}

#[test]
fn exclude_holds_for_a_folder_and_for_a_named_file() {
    let repo = Repo::new("files-exclude");
    repo.file("nondum.toml", "exclude = [\"vendor/\", \"*.gen.rs\"]\n")
        .file("vendor/v.rs", "// TODO: theirs\n")
        .file("src/a.gen.rs", "// TODO: made\n")
        .file("src/a.rs", "// TODO: ours\n");

    assert_eq!(listed(&repo, &[]), ["src/a.rs"]);
    assert_eq!(
        listed(&repo, &["vendor/v.rs", "src/a.gen.rs", "src/a.rs"]),
        ["src/a.rs"]
    );
    assert_eq!(listed(&repo, &["vendor"]), Vec::<String>::new());
}

#[test]
fn a_file_named_twice_counts_once() {
    let repo = Repo::new("files-twice");
    repo.file("src/a.rs", "// TODO: once\n");

    assert_eq!(listed(&repo, &[".", "src", "src/a.rs"]), ["src/a.rs"]);
}

#[test]
fn files_of_an_unknown_type_are_counted() {
    let repo = Repo::new("files-unknown");
    repo.file("a.rs", "")
        .file("LICENSE", "TODO: text\n")
        .file("photo.png", "# TODO: x\n");

    let run = repo.run(&["lint"]);

    assert_eq!(
        run.stdout,
        "0 errors, 0 warnings, 0 info. Files checked: 1. Skipped, unknown type: 2.\n"
    );
}

#[test]
fn a_script_without_an_extension_is_told_by_its_first_line() {
    let repo = Repo::new("files-shebang");
    repo.file("a", "#!/bin/sh\n# TODO: a\n")
        .file("b", "#!/usr/bin/env bash\n# TODO: b\n")
        .file("c", "#!/usr/bin/env -S python3.13 -I\n# TODO: c\n")
        .file("d", "#!/usr/bin/ruby\n# TODO: d\n")
        .file("e", "# TODO: no first line\n")
        .file("f.cfg", "#!/bin/sh\n# TODO: has an extension\n");

    assert_eq!(listed(&repo, &[]), ["a", "b", "c"]);
}
