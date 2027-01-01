use std::io::{self, PipeReader, Read};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use crate::failure::Failure;
use crate::program;
use crate::project::Project;
use crate::watchdog;

const LONGEST_WAIT: Duration = Duration::from_secs(60);
const UNREADABLE: &str = "Cannot read the answer of the program";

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

fn answer_of(mut command: Command, is_over: impl Fn() -> bool) -> Result<String, Failure> {
    let (reader, output) = io::pipe().map_err(Failure::during(UNREADABLE))?;
    command.stdout(output);
    let answer = read_aside(reader);
    let begin = Instant::now();
    let must_stop = || is_over() || begin.elapsed() > LONGEST_WAIT;
    let program = watchdog::Program {
        command,
        time_to_stop: Duration::ZERO,
        failure: program::start_failure,
    };
    let status = watchdog::run(program, must_stop)?;

    match status {
        Some(status) if status.success() => answer
            .recv_timeout(LONGEST_WAIT)
            .map_err(Failure::during(UNREADABLE))?
            .map_err(Failure::during(UNREADABLE)),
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

/// A long answer fills the pipe, and the program would wait for its reader.
fn read_aside(mut reader: PipeReader) -> Receiver<io::Result<String>> {
    let (sender, receiver) = mpsc::channel();

    thread::spawn(move || {
        let mut text = String::new();
        let answer = reader.read_to_string(&mut text).map(|_| text);

        sender.send(answer)
    });

    receiver
}
