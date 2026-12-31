pub(crate) mod interruption;

use std::io::Write;
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, Stdio};

use crate::failure::Failure;

/// It outlives this command when somebody kills it. A line, or the end of its input, stops the
/// group; a second line, or the delay, kills it.
const SCRIPT: &str =
    "trap '' TERM HUP INT; read -r line; kill -TERM 0; read -r line || sleep 30; kill -KILL 0";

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
