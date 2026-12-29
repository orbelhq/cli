use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use super::interruption::Interruption;
use super::start_log::StartLog;
use crate::failure::Failure;
use crate::program::start_failure;

const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// A program has 25 seconds to finish its work, and 5 more to leave.
const STOP_TIMEOUT: Duration = Duration::from_secs(30);

/// It outlives this command when somebody kills it. A line, or the end of its input, stops the group;
/// a second line, or the delay, kills it.
const SUPERVISOR_SCRIPT: &str =
    "trap '' TERM HUP INT; read -r line; kill -TERM 0; read -r line || sleep 30; kill -KILL 0";

pub(super) struct ProcessGroup {
    supervisor: Child,
    supervisor_input: ChildStdin,
    programs: Vec<Program>,
    log: Arc<StartLog>,
}

struct Program {
    name: &'static str,
    process: Child,
    readers: Vec<JoinHandle<io::Result<()>>>,
}

impl ProcessGroup {
    pub(super) fn start(
        log: &Arc<StartLog>,
        commands: Vec<(&'static str, Command)>,
    ) -> Result<Self, Failure> {
        let mut group = Self::new(log)?;

        for (name, command) in commands {
            if let Err(failure) = group.add(name, command) {
                group.kill()?;
                return Err(failure);
            }
        }

        Ok(group)
    }

    fn new(log: &Arc<StartLog>) -> Result<Self, Failure> {
        let mut supervisor = Command::new("sh")
            .args(["-c", SUPERVISOR_SCRIPT])
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(Failure::during("Cannot start sh, which stops the programs"))?;
        let supervisor_input = supervisor
            .stdin
            .take()
            .ok_or_else(|| Failure::refused("Cannot give orders to sh."))?;

        Ok(Self {
            supervisor,
            supervisor_input,
            programs: Vec::new(),
            log: Arc::clone(log),
        })
    }

    fn add(&mut self, name: &'static str, mut command: Command) -> Result<(), Failure> {
        let group_id = i32::try_from(self.supervisor.id())
            .map_err(Failure::during("Cannot group the programs"))?;
        let mut process = command
            .process_group(group_id)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| start_failure(&error))?;
        let output = process
            .stdout
            .take()
            .map(|output| self.copy_to_the_log(output));
        let errors = process
            .stderr
            .take()
            .map(|errors| self.copy_to_the_log(errors));
        let readers = output.into_iter().chain(errors).collect();

        self.programs.push(Program {
            name,
            process,
            readers,
        });

        Ok(())
    }

    fn copy_to_the_log(
        &self,
        output: impl io::Read + Send + 'static,
    ) -> JoinHandle<io::Result<()>> {
        let log = Arc::clone(&self.log);

        thread::spawn(move || log.copy_lines(output))
    }

    pub(super) fn exited_program(&mut self) -> Result<Option<ExitedProgram>, Failure> {
        for program in &mut self.programs {
            let status = program
                .process
                .try_wait()
                .map_err(Failure::during("Cannot follow a program"))?;

            if let Some(status) = status {
                return Ok(Some(ExitedProgram {
                    name: program.name,
                    status,
                }));
            }
        }

        Ok(None)
    }

    pub(super) fn stop(mut self, interruption: &Interruption) -> Result<(), Failure> {
        let deadline = Instant::now() + STOP_TIMEOUT;

        if let Err(failure) = self.send("stop\n") {
            self.kill()?;
            return Err(failure);
        }

        while self.is_running()? && Instant::now() < deadline && !interruption.is_repeated() {
            sleep(POLL_INTERVAL);
        }

        self.kill()
    }

    fn kill(mut self) -> Result<(), Failure> {
        let sent = self.send("stop\nkill\n");

        // Somebody else may have killed the supervisor first.
        self.programs.iter_mut().try_for_each(Program::kill)?;
        sent?;
        self.supervisor
            .wait()
            .map_err(Failure::during("Cannot stop the programs"))?;

        self.programs
            .into_iter()
            .try_for_each(Program::wait_for_readers)
    }

    fn send(&mut self, lines: &str) -> Result<(), Failure> {
        self.supervisor_input
            .write_all(lines.as_bytes())
            .map_err(Failure::during("Cannot stop the programs"))
    }

    fn is_running(&mut self) -> Result<bool, Failure> {
        let states: io::Result<Vec<_>> = self
            .programs
            .iter_mut()
            .map(|program| program.process.try_wait())
            .collect();

        Ok(states
            .map_err(Failure::during("Cannot follow a program"))?
            .iter()
            .any(Option::is_none))
    }
}

pub(super) struct ExitedProgram {
    name: &'static str,
    pub(super) status: ExitStatus,
}

impl ExitedProgram {
    pub(super) fn failure(&self) -> Failure {
        Failure::refused(format!(
            "orbel {} stopped by itself ({}). The reason is above.",
            self.name, self.status
        ))
    }
}

impl Program {
    fn kill(&mut self) -> Result<(), Failure> {
        self.process
            .kill()
            .and_then(|()| self.process.wait())
            .map(drop)
            .map_err(Failure::during("Cannot stop a program"))
    }

    fn wait_for_readers(self) -> Result<(), Failure> {
        for reader in self.readers {
            reader
                .join()
                .map_err(|_| Failure::refused("The log stopped too early."))?
                .map_err(Failure::during("Cannot write the log"))?;
        }

        Ok(())
    }
}
