mod common;

use std::process::Command;

use common::Repo;

#[test]
fn version_flag_prints_name_and_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_nondum"))
        .arg("--version")
        .output()
        .expect("run nondum");

    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        concat!("nondum ", env!("CARGO_PKG_VERSION"), "\n")
    );
}

#[test]
fn help_is_plain_in_a_pipe() {
    let repo = Repo::new("help-plain");

    for args in [&["--help"][..], &["check", "--help"]] {
        let run = repo.run_in_plain_pipe(args);

        assert!(!run.stdout.contains('\u{1b}'), "{args:?}: {:?}", run.stdout);
    }
}

#[test]
fn help_of_every_command_has_colour_when_forced() {
    let repo = Repo::new("help-colour");

    for command in [&[][..], &["lint"], &["check"], &["list"]] {
        let run = repo.run_forcing_colour(&[command, &["--help"]].concat());

        // Bold green for a header, bold cyan for what is typed as written.
        for style in ["\u{1b}[1m\u{1b}[32mUsage:", "\u{1b}[1m\u{1b}[36m--help"] {
            assert!(run.stdout.contains(style), "{command:?}: {:?}", run.stdout);
        }
    }
}
