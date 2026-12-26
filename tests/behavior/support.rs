//! Helpers the behavior tests share.

use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::process::Command;

use rexpect::session::{PtySession, spawn_command};
use tempfile::TempDir;

/// The version of stan. A release raises it, so no test can write it down.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// What one run of the command did.
pub struct Run {
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
}

/// A git repo in a scratch folder.
pub struct Repo {
    scratch: TempDir,
}

impl Repo {
    pub fn new(files: &[(&str, &str)]) -> Self {
        let repo = Self {
            scratch: tempfile::tempdir().unwrap(),
        };
        fs::create_dir(repo.root()).unwrap();
        let done = Command::new("git").args(["init", "--quiet"]).arg(repo.root()).status();
        assert!(done.expect("git starts").success());
        for (path, text) in files {
            repo.write(path, text);
        }
        repo
    }

    pub fn root(&self) -> PathBuf {
        self.scratch.path().join("repo")
    }

    pub fn write(&self, path: &str, text: &str) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    #[track_caller]
    pub fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))
    }

    pub fn remove(&self, path: &str) {
        fs::remove_file(self.root().join(path)).unwrap();
    }

    pub fn has(&self, path: &str) -> bool {
        self.root().join(path).exists()
    }

    /// Make a symlink. Its target is relative to the folder the link is in.
    pub fn link(&self, path: &str, target: &str) {
        symlink(target, self.root().join(path)).unwrap();
    }

    /// Let git track every file that is there now.
    pub fn track(&self) {
        let mut git = Command::new("git");
        git.args(["add", "--all"]).current_dir(self.root());
        assert!(git.status().expect("git starts").success());
    }

    pub fn stan(&self, arguments: &[&str]) -> Run {
        finish(self.command().args(arguments))
    }

    /// The stan command in the repo.
    pub fn command(&self) -> Command {
        self.with_own_mise(command(&self.root()))
    }

    /// Start stan in a terminal that always passes Ctrl-C on as a key. The prompt only sets that up after it shows its
    /// question, so a quick Ctrl-C would end stan instead.
    pub fn terminal(&self, arguments: &[&str]) -> PtySession {
        let stan = self.command();
        let mut shell = Command::new("sh");
        shell
            .args(["-c", "stty -isig && exec \"$0\" \"$@\""])
            .arg(stan.get_program())
            .args(arguments);
        shell.current_dir(self.root());
        for (name, value) in stan.get_envs() {
            match value {
                Some(value) => shell.env(name, value),
                None => shell.env_remove(name),
            };
        }
        shell.env("NO_COLOR", "1").env("TERM", "xterm");
        spawn_command(shell, Some(10_000)).expect("the shell starts")
    }

    pub fn mise(&self, arguments: &[&str]) -> Run {
        let mut mise = Command::new("mise");
        // On GitHub, mise prints color although nothing reads it there.
        mise.args(arguments).current_dir(self.root()).env("NO_COLOR", "1");
        finish(&mut self.with_own_mise(mise))
    }

    /// Let a program in the repo use the tools that every test shares, in Cargo's target folder. Tests must not install
    /// them at the same time.
    pub fn with_shared_tools(&self, mut command: Command) -> Command {
        command.current_dir(self.root());
        let mut command = self.with_own_mise(command);
        for name in ["DATA", "CACHE"] {
            let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("mise").join(name);
            command.env(format!("MISE_{name}_DIR"), folder);
        }
        // One line for each finding, so that a test can read them.
        command
            .env("RUFF_OUTPUT_FORMAT", "concise")
            .env("TY_OUTPUT_FORMAT", "concise")
            .env("NO_COLOR", "1");
        command
    }

    /// Give mise its own folders, so the user's settings neither matter nor change. With one of these variables, which
    /// GitHub or mise's action for it sets, it would trust every repo.
    fn with_own_mise(&self, mut command: Command) -> Command {
        for variable in ["CI", "GITHUB_ACTIONS", "MISE_TRUSTED_CONFIG_PATHS", "MISE_YES"] {
            command.env_remove(variable);
        }
        // On Linux, mise shortens the long name of a command, and some tests look for that name.
        command.env("MISE_TRUNCATE", "false");
        for name in ["DATA", "CACHE", "STATE", "CONFIG"] {
            let folder = self.scratch.path().join("mise").join(name);
            command.env(format!("MISE_{name}_DIR"), folder);
        }
        command
    }
}

/// Run stan in a directory. Its output is piped, so it is plain text.
pub fn stan(directory: &Path, arguments: &[&str]) -> Run {
    finish(command(directory).args(arguments))
}

/// The stan command in a directory, without the color settings of the shell that runs the tests.
pub fn command(directory: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_stan"));
    command.current_dir(directory);
    for variable in ["NO_COLOR", "CLICOLOR", "CLICOLOR_FORCE"] {
        command.env_remove(variable);
    }
    command
}

pub fn press(terminal: &mut PtySession, keys: &str) {
    terminal.send(keys).unwrap();
    terminal.flush().unwrap();
}

pub fn finish(command: &mut Command) -> Run {
    let done = command.output().expect("the program starts");
    Run {
        code: done.status.code(),
        out: String::from_utf8(done.stdout).expect("the output is UTF-8"),
        err: String::from_utf8(done.stderr).expect("the errors are UTF-8"),
    }
}
