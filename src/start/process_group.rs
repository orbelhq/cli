use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use super::start_log::StartLog;
use crate::failure::Failure;
use crate::program::start_failure;
use crate::watchdog::Watchdog;

const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// A program has 25 seconds to finish its work, and 5 more to leave.
const STOP_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) struct ProcessGroup {
    watchdog: Watchdog,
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
        Self::start_with(log, |group| {
            commands
                .into_iter()
                .try_for_each(|(name, command)| group.add(name, command))
        })
    }

    /// When one of the programs cannot start, none stays.
    pub(super) fn start_with(
        log: &Arc<StartLog>,
        add_programs: impl FnOnce(&mut Self) -> Result<(), Failure>,
    ) -> Result<Self, Failure> {
        let mut group = Self::new(log)?;

        if let Err(failure) = add_programs(&mut group) {
            group.kill()?;
            return Err(failure);
        }

        Ok(group)
    }

    fn new(log: &Arc<StartLog>) -> Result<Self, Failure> {
        Ok(Self {
            watchdog: Watchdog::start()?,
            programs: Vec::new(),
            log: Arc::clone(log),
        })
    }

    pub(super) fn add(&mut self, name: &'static str, mut command: Command) -> Result<(), Failure> {
        let group_id = self.id()?;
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

    pub(super) fn id(&self) -> Result<i32, Failure> {
        self.watchdog.group_id()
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

    /// Says how each program ended.
    pub(super) fn stop(
        mut self,
        must_hurry: impl Fn() -> bool,
    ) -> Result<Vec<ExitStatus>, Failure> {
        let deadline = Instant::now() + STOP_TIMEOUT;

        if let Err(failure) = self.watchdog.stop_group() {
            self.kill()?;
            return Err(failure);
        }

        while self.is_running()? && Instant::now() < deadline && !must_hurry() {
            sleep(POLL_INTERVAL);
        }

        self.kill()
    }

    fn kill(mut self) -> Result<Vec<ExitStatus>, Failure> {
        let sent = self.watchdog.kill_group();

        // Somebody else may have killed the watchdog first.
        let statuses = self
            .programs
            .iter_mut()
            .map(Program::kill)
            .collect::<Result<_, _>>()?;
        sent?;
        self.watchdog.wait()?;

        self.programs
            .into_iter()
            .try_for_each(Program::wait_for_readers)?;

        Ok(statuses)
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
    fn kill(&mut self) -> Result<ExitStatus, Failure> {
        self.process
            .kill()
            .and_then(|()| self.process.wait())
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
