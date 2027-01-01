pub(crate) mod answer;
pub(crate) mod interruption;

use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::failure::Failure;

/// It outlives this command when somebody kills it. A line, or the end of its input, stops the
/// group; a second line, or the delay, kills it.
const SCRIPT: &str =
    "trap '' TERM HUP INT; read -r line; kill -TERM 0; read -r line || sleep 30; kill -KILL 0";

const POLL_INTERVAL: Duration = Duration::from_millis(100);

pub(crate) struct Program {
    pub(crate) command: Command,
    /// It can finish what it writes before it is killed.
    pub(crate) time_to_stop: Duration,
    pub(crate) failure: fn(&io::Error) -> Failure,
}

/// Runs a program until its end, or until somebody must stop it: then nothing comes back.
pub(crate) fn run(
    program: Program,
    is_over: impl Fn() -> bool,
) -> Result<Option<ExitStatus>, Failure> {
    let Program {
        mut command,
        time_to_stop,
        failure,
    } = program;
    let mut watchdog = Watchdog::start()?;
    let mut program = command
        .process_group(watchdog.group_id()?)
        .stdin(Stdio::null())
        .spawn();
    let status = program
        .as_mut()
        .map_or(Ok(None), |program| follow(program, is_over));

    if let (Ok(program), Ok(None)) = (&mut program, &status) {
        watchdog.stop_group()?;
        let end = Instant::now() + time_to_stop;
        follow(program, || Instant::now() >= end).map_err(|error| failure(&error))?;
    }

    let stopped = watchdog.kill_group().and(watchdog.wait());
    program
        .and_then(|mut program| program.wait())
        .map_err(|error| failure(&error))?;
    stopped?;

    status.map_err(|error| failure(&error))
}

fn follow(program: &mut Child, is_over: impl Fn() -> bool) -> io::Result<Option<ExitStatus>> {
    loop {
        match program.try_wait()? {
            None if is_over() => return Ok(None),
            None => sleep(POLL_INTERVAL),
            status => return Ok(status),
        }
    }
}

/// The first process of a group: no program of this group outlives this command.
pub(crate) struct Watchdog {
    process: Child,
    input: ChildStdin,
}

impl Watchdog {
    pub(crate) fn start() -> Result<Self, Failure> {
        let mut process = Command::new("sh")
            .args(["-c", SCRIPT])
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(Failure::during("Cannot start sh, which stops the programs"))?;
        let input = process
            .stdin
            .take()
            .ok_or_else(|| Failure::refused("Cannot give orders to sh."))?;

        Ok(Self { process, input })
    }

    pub(crate) fn group_id(&self) -> Result<i32, Failure> {
        i32::try_from(self.process.id()).map_err(Failure::during("Cannot group the programs"))
    }

    pub(crate) fn stop_group(&mut self) -> Result<(), Failure> {
        self.send("stop\n")
    }

    pub(crate) fn kill_group(&mut self) -> Result<(), Failure> {
        self.send("stop\nkill\n")
    }

    pub(crate) fn wait(mut self) -> Result<(), Failure> {
        self.process
            .wait()
            .map(drop)
            .map_err(Failure::during("Cannot stop the programs"))
    }

    fn send(&mut self, lines: &str) -> Result<(), Failure> {
        self.input
            .write_all(lines.as_bytes())
            .map_err(Failure::during("Cannot stop the programs"))
    }
}
