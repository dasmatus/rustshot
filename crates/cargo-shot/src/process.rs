use crate::error::{Error, Result};
use std::process::{Command, Output, Stdio};
use tracing::debug;

pub fn run_captured(command: &mut Command) -> Result<Output> {
    let program = command.get_program().to_string_lossy().into_owned();
    debug!(program = %program, "spawn captured");
    command.stdin(Stdio::null());
    command.stdout(Stdio::piped());
    command.stderr(Stdio::piped());
    let output = command
        .output()
        .map_err(|err| Error::io(format!("failed to spawn {program}: {err}")))?;
    if output.status.success() {
        Ok(output)
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(Error::process(program, output.status, stderr))
    }
}

pub fn run_inherit(command: &mut Command) -> Result<()> {
    let program = command.get_program().to_string_lossy().into_owned();
    debug!(program = %program, "spawn inherit");
    let status = command
        .status()
        .map_err(|err| Error::io(format!("failed to spawn {program}: {err}")))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::process(
            program,
            status,
            "see the child process stderr above",
        ))
    }
}
