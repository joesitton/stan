//! Helpers the behavior tests share.

use std::path::Path;
use std::process::Command;

/// What one run of the command did.
pub struct Run {
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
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

pub fn finish(command: &mut Command) -> Run {
    let done = command.output().expect("stan starts");
    Run {
        code: done.status.code(),
        out: String::from_utf8(done.stdout).expect("the output is UTF-8"),
        err: String::from_utf8(done.stderr).expect("the errors are UTF-8"),
    }
}
