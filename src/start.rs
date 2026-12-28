//! Runs the whole project on the machine of a developer.

mod code;
mod group;
mod interruption;
mod journal;
mod local;
mod log_line;
mod ports;

use std::net::{Ipv4Addr, TcpStream};
use std::process::Command;
use std::sync::Arc;
use std::thread::{self, sleep};
use std::time::Duration;

use code::Code;
use group::Group;
use interruption::Interruption;
use journal::Journal;
use ports::Ports;

use crate::failure::Failure;
use crate::program;
use crate::project::Project;
use crate::update;

const PAUSE: Duration = Duration::from_millis(300);

/// Why the programs of a project were stopped.
enum End {
    Interrupted,
    Changed,
}

struct Start<'project> {
    project: &'project Project,
    journal: Arc<Journal>,
    interruption: Interruption,
    ports: Option<Ports>,
    /// The code that the programs run.
    code: Code,
}

/// Starts the API and its background work, and starts them again after each change, until somebody stops it.
pub(crate) fn start(project: &Project) -> Result<(), Failure> {
    let mut start = Start {
        project,
        journal: Arc::new(Journal::open(&project.root)?),
        interruption: Interruption::listen()?,
        ports: None,
        code: Code::of(&project.root),
    };

    start.look_for_news();
    let end = start.until_somebody_stops_it();

    if let Err(failure) = &end {
        start.journal.keep(failure)?;
    }

    end
}

impl Start<'_> {
    /// Asks on the side if this command has a newer version. A machine without network works as well.
    fn look_for_news(&self) {
        let journal = Arc::clone(&self.journal);

        if journal.is_read_by_a_person {
            thread::spawn(move || match update::news() {
                Ok(Some(text)) => journal.say(&text),
                Ok(None) | Err(_) => Ok(()),
            });
        }
    }

    fn until_somebody_stops_it(&mut self) -> Result<(), Failure> {
        let mut end = self.run()?;

        while let End::Changed = end {
            self.journal.say("A file changed: starting again.")?;

            // The person is writing: a mistake now waits for its correction. At the first start, it ends the command.
            end = match self.run() {
                Ok(end) => end,
                Err(failure) => self.wait_after(&failure)?,
            };
        }

        Ok(())
    }

    /// Brings the database up to date, then runs the API and its worker until something happens.
    fn run(&mut self) -> Result<End, Failure> {
        self.code = Code::of(&self.project.root);
        let settings = local::prepare(self.project, &self.journal)?;
        self.ports = Some(Ports::take(&settings, self.ports.take())?);
        // The settings that were just written are not a change.
        self.code = Code::of(&self.project.root);

        match self.migrate()? {
            Some(end) => Ok(end),
            None => self.serve(),
        }
    }

    fn migrate(&self) -> Result<Option<End>, Failure> {
        let mut group = Group::start(&self.journal, vec![("migrate", self.program("migrate")?)])?;

        let ended = loop {
            let ended = group.ended()?;

            if ended.is_some() || self.interruption.is_asked() {
                break ended;
            }

            sleep(PAUSE);
        };

        group.stop(&self.interruption)?;

        match ended {
            None => Ok(Some(End::Interrupted)),
            Some(ended) if ended.status.success() => Ok(None),
            Some(ended) => Err(ended.failure()),
        }
    }

    fn serve(&self) -> Result<End, Failure> {
        let commands = vec![
            ("serve", self.program("serve")?),
            ("worker", self.program("worker")?),
        ];
        let mut group = Group::start(&self.journal, commands)?;
        let mut is_shown = false;

        let end = loop {
            if let Some(ended) = group.ended()? {
                break Err(ended.failure());
            }

            if let Some(end) = self.end() {
                break Ok(end);
            }

            is_shown = is_shown || self.show_address()?;
            sleep(PAUSE);
        };

        group.stop(&self.interruption)?;

        end
    }

    fn program(&self, word: &str) -> Result<Command, Failure> {
        let mut command = program::asked(self.project, &[word.into()])?;
        command.envs(self.ports.iter().flat_map(Ports::to_give));

        Ok(command)
    }

    fn end(&self) -> Option<End> {
        if self.interruption.is_asked() {
            return Some(End::Interrupted);
        }

        (Code::of(&self.project.root) != self.code).then_some(End::Changed)
    }

    /// Says where the API is, once it answers.
    fn show_address(&self) -> Result<bool, Failure> {
        let port = self.ports.as_ref().map_or(0, Ports::api);
        let is_open = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_ok();

        if is_open {
            self.journal.say(&format!(
                "Your API is at http://localhost:{port}. Ctrl+C stops it."
            ))?;
        }

        Ok(is_open)
    }

    fn wait_after(&self, failure: &Failure) -> Result<End, Failure> {
        self.journal
            .say(&format!("{failure} Waiting for a change."))?;

        loop {
            if let Some(end) = self.end() {
                return Ok(end);
            }

            sleep(PAUSE);
        }
    }
}
