#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const TODAY: &str = "2027-03-01";

pub struct Repo {
    pub root: PathBuf,
}

pub struct Run {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

impl Repo {
    /// An empty git repository of this test's own; `name` must be unique.
    pub fn new(name: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        if root.exists() {
            fs::remove_dir_all(&root).unwrap();
        }
        fs::create_dir_all(root.join(".git")).unwrap();
        Self { root }
    }

    pub fn file(&self, path: &str, content: &str) -> &Self {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
        self
    }

    pub fn run(&self, args: &[&str]) -> Run {
        self.run_in(".", args)
    }

    pub fn run_in(&self, folder: &str, args: &[&str]) -> Run {
        let mut command = self.command(folder, args);
        // CI runners force colour, which would put escape codes in the output
        command.env_remove("CLICOLOR_FORCE").env("NO_COLOR", "1");
        output(command)
    }

    /// With nothing set that asks for colour or forbids it.
    pub fn run_in_plain_pipe(&self, args: &[&str]) -> Run {
        let mut command = self.command(".", args);
        command.env_remove("CLICOLOR_FORCE").env_remove("NO_COLOR");
        output(command)
    }

    pub fn run_forcing_colour(&self, args: &[&str]) -> Run {
        let mut command = self.command(".", args);
        command.env("CLICOLOR_FORCE", "1").env_remove("NO_COLOR");
        output(command)
    }

    fn command(&self, folder: &str, args: &[&str]) -> Command {
        let home = self.root.join(".git/home");
        let mut command = Command::new(env!("CARGO_BIN_EXE_nondum"));
        command
            .args(args)
            .current_dir(self.root.join(folder))
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", &home);
        command
    }
}

fn output(mut command: Command) -> Run {
    let output = command.output().expect("run nondum");
    Run {
        code: output.status.code().expect("exit code"),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}
