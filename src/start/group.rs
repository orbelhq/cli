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

/// It outlives this command when somebody kills it. A line, or the end of its input, stops the group;
/// a second line, or the delay, kills it.
const GUARD: &str =
    "trap '' TERM HUP INT; read -r line; kill -TERM 0; read -r line || sleep 30; kill -KILL 0";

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

    pub(super) fn first_ended(&mut self) -> Result<Option<Ended>, Failure> {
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

    fn kill(mut self) -> Result<(), Failure> {
        let ordered = self.order("stop\nkill\n");

        // Somebody else may have killed the guard first.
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
