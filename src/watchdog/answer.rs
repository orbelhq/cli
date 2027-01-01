use std::io::{self, PipeReader, Read};
use std::process::ExitStatus;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

use super::Program;
use crate::failure::Failure;

const UNREADABLE: &str = "Cannot read the answer of the program";

/// What a program writes for this command, and not for the person.
pub(crate) struct Answer {
    pub(crate) status: ExitStatus,
    pub(crate) text: String,
}

/// Nothing comes back from a program that somebody stopped, or that took too long.
pub(crate) fn read(
    mut program: Program,
    longest_wait: Duration,
    is_over: impl Fn() -> bool,
) -> Result<Option<Answer>, Failure> {
    let (reader, output) = io::pipe().map_err(Failure::during(UNREADABLE))?;
    program.command.stdout(output);
    let text = read_aside(reader);
    let begin = Instant::now();
    let must_stop = || is_over() || begin.elapsed() > longest_wait;
    let Some(status) = super::run(program, must_stop)? else {
        return Ok(None);
    };
    let text = text
        .recv_timeout(longest_wait)
        .map_err(Failure::during(UNREADABLE))?
        .map_err(Failure::during(UNREADABLE))?;

    Ok(Some(Answer { status, text }))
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
