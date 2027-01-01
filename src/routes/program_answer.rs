use std::process::{Command, Stdio};
use std::time::Duration;

use crate::failure::Failure;
use crate::program;
use crate::project::Project;
use crate::watchdog::{Program, answer};

const LONGEST_WAIT: Duration = Duration::from_secs(60);

/// The JSON of the project. The person sees the errors of the program.
pub(crate) fn read(project: &Project) -> Result<String, Failure> {
    answer_of(program::summary_command(project), || false)
}

/// The same JSON, for who only offers advice: the errors of the program are not shown.
pub(crate) fn read_silently(
    project: &Project,
    is_over: impl Fn() -> bool,
) -> Result<String, Failure> {
    let mut command = program::summary_command(project);
    command.stderr(Stdio::null());

    answer_of(command, is_over)
}

fn answer_of(command: Command, is_over: impl Fn() -> bool) -> Result<String, Failure> {
    let program = Program {
        command,
        time_to_stop: Duration::ZERO,
        failure: program::start_failure,
    };

    match answer::read(program, LONGEST_WAIT, is_over)? {
        Some(answer) if answer.status.success() => Ok(answer.text),
        Some(_) => Err(Failure::refused(
            "The program of the project did not give its addresses. Correct what it says above, \
             then try again.",
        )),
        None => Err(Failure::refused(
            "The program of the project gave no answer after 60 seconds, so orbel stopped it. \
             Look for what waits in the files of EntryPoints/, then try again.",
        )),
    }
}
