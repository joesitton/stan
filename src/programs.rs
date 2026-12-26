//! Running the programs that stan asks about a repo.

use std::io;
use std::process::{Command, Stdio};

/// What to say when one of the tools for lint doesn't start. mise has them, so they can be missing outside its commands.
pub fn not_started(command: &Command, error: &io::Error) -> String {
    let program = command.get_program().display();
    match error.kind() {
        io::ErrorKind::NotFound => format!("stan needs {program}, which isn't installed; use mise run lint"),
        _ => format!("{program}: {error}"),
    }
}

/// What a program prints. An error names the program and repeats what it reported.
pub fn output(command: &mut Command) -> Result<String, String> {
    let program = command.get_program().display().to_string();
    let done = command
        .stdin(Stdio::null())
        .output()
        .map_err(|error| match error.kind() {
            io::ErrorKind::NotFound => format!("stan needs {program}, which isn't installed"),
            _ => format!("{program}: {error}"),
        })?;
    if !done.status.success() {
        let reported = String::from_utf8_lossy(&done.stderr);
        return Err(format!("{program} failed: {}", reported.trim()));
    }
    String::from_utf8(done.stdout).map_err(|_| format!("{program} printed text that is not UTF-8"))
}
