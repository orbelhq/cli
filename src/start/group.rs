use std::io::{self, Write};
use std::os::unix::process::CommandExt;
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::thread::{self, JoinHandle, sleep};
use std::time::{Duration, Instant};

use super::interruption::Interruption;
use super::journal::Journal;
use crate::failure::Failure;
use crate::program::not_started;

const PAUSE: Duration = Duration::from_millis(50);
/// A program has 25 seconds to finish its work, and 5 more to leave.
const PATIENCE: Duration = Duration::from_secs(30);

/// Leads the group of the programs, and outlives this command when it is killed: its input then closes. It asks the
/// group to stop at the first line or at the end of its input, then kills it at the second line, or after a delay.
const GUARD: &str =
    "trap '' TERM HUP INT; read -r line; kill -TERM 0; read -r line || sleep 30; kill -KILL 0";

/// Programs that start together and stop together, with everything that they started.
pub(super) struct Group {
    guard: Child,
    orders: ChildStdin,
    programs: Vec<Program>,
    journal: Arc<Journal>,
}

struct Program {
    name: &'static str,
    process: Child,
    readers: Vec<JoinHandle<io::Result<()>>>,
}

impl Group {
    /// Starts every program, or none when one of them cannot start.
    pub(super) fn start(
        journal: &Arc<Journal>,
        commands: Vec<(&'static str, Command)>,
    ) -> Result<Self, Failure> {
        let mut group = Self::empty(journal)?;

        for (name, command) in commands {
            if let Err(failure) = group.add(name, command) {
                group.kill()?;
                return Err(failure);
            }
        }

        Ok(group)
    }

    fn empty(journal: &Arc<Journal>) -> Result<Self, Failure> {
        let mut guard = Command::new("sh")
            .args(["-c", GUARD])
            .process_group(0)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(Failure::during("Cannot start sh, which stops the programs"))?;
        let orders = guard
            .stdin
            .take()
            .ok_or_else(|| Failure::refused("Cannot give orders to sh."))?;

        Ok(Self {
            guard,
            orders,
            programs: Vec::new(),
            journal: Arc::clone(journal),
        })
    }

    fn add(&mut self, name: &'static str, mut command: Command) -> Result<(), Failure> {
        let leader =
            i32::try_from(self.guard.id()).map_err(Failure::during("Cannot group the programs"))?;
        let mut process = command
            .process_group(leader)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|error| not_started(&error))?;
        let output = process.stdout.take().map(|output| self.read(output));
        let errors = process.stderr.take().map(|errors| self.read(errors));
        let readers = output.into_iter().chain(errors).collect();

        self.programs.push(Program {
            name,
            process,
            readers,
        });

        Ok(())
    }

    fn read(&self, output: impl io::Read + Send + 'static) -> JoinHandle<io::Result<()>> {
        let journal = Arc::clone(&self.journal);

        thread::spawn(move || journal.follow(output))
    }

    /// The first program that ended by itself.
    pub(super) fn ended(&mut self) -> Result<Option<Ended>, Failure> {
        for program in &mut self.programs {
            let status = program
                .process
                .try_wait()
                .map_err(Failure::during("Cannot follow a program"))?;

            if let Some(status) = status {
                return Ok(Some(Ended {
                    name: program.name,
                    status,
                }));
            }
        }

        Ok(None)
    }

    /// Lets the programs finish their work. A second Ctrl+C stops them at once.
    pub(super) fn stop(mut self, interruption: &Interruption) -> Result<(), Failure> {
        let end = Instant::now() + PATIENCE;

        if let Err(failure) = self.order("stop\n") {
            self.kill()?;
            return Err(failure);
        }

        while self.is_running()? && Instant::now() < end && !interruption.is_insisted() {
            sleep(PAUSE);
        }

        self.kill()
    }

    /// Kills what is left of the group, the guard included, then reads the last lines.
    fn kill(mut self) -> Result<(), Failure> {
        let ordered = self.order("stop\nkill\n");

        // Also one by one: the guard may have been killed first, by somebody else.
        self.programs.iter_mut().try_for_each(Program::kill)?;
        ordered?;
        self.guard
            .wait()
            .map_err(Failure::during("Cannot stop the programs"))?;

        self.programs.into_iter().try_for_each(Program::finish)
    }

    fn order(&mut self, words: &str) -> Result<(), Failure> {
        self.orders
            .write_all(words.as_bytes())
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

/// A program that ended by itself.
pub(super) struct Ended {
    name: &'static str,
    pub(super) status: ExitStatus,
}

impl Ended {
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

    /// Reads its last lines. They end here, because nothing of its group is left.
    fn finish(self) -> Result<(), Failure> {
        for reader in self.readers {
            reader
                .join()
                .map_err(|_| Failure::refused("The journal stopped too early."))?
                .map_err(Failure::during("Cannot write the journal"))?;
        }

        Ok(())
    }
}
