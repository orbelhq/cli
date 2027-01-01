use std::process::Stdio;
use std::time::Duration;

use crate::composer;
use crate::failure::Failure;
use crate::program;
use crate::project::Project;
use crate::watchdog::Program;
use crate::watchdog::answer::{self, Answer};

/// The first run reads the whole project, and each package that it uses.
const LONGEST_WAIT: Duration = Duration::from_secs(600);

/// A tool of the project, which reads its own settings at the root.
pub(super) struct Tool {
    pub(super) name: &'static str,
    pub(super) program: &'static str,
    /// What Composer installs for it.
    pub(super) packages: &'static str,
    pub(super) settings: &'static str,
}

impl Tool {
    pub(super) fn run(&self, project: &Project, words: &[&str]) -> Result<Answer, Failure> {
        self.require(project)?;
        let mut command = program::tool(project, self.program, words);
        command.stderr(Stdio::null());
        let program = Program {
            command,
            time_to_stop: Duration::ZERO,
            failure: program::start_failure,
        };

        answer::read(program, LONGEST_WAIT, || false)?.ok_or_else(|| {
            Failure::refused(format!(
                "{} did not finish after 10 minutes, so orbel stopped it.",
                self.name
            ))
        })
    }

    /// Without its settings, a tool takes its own, or checks nothing.
    pub(super) fn require(&self, project: &Project) -> Result<(), Failure> {
        let Self {
            name,
            program,
            packages,
            settings,
        } = self;

        if !project.root.join("vendor/bin").join(program).is_file() {
            return Err(Failure::refused(format!(
                "{name} is missing in this project. Run: {}",
                composer::command_line(&format!("require --dev {packages}"))
            )));
        }
        if !project.root.join(settings).is_file() {
            return Err(Failure::refused(format!(
                "{settings} is missing, and {name} reads its settings there. Copy it from \
                 https://github.com/orbelhq/php, then try again."
            )));
        }

        Ok(())
    }

    /// Its own errors are long, so the person asks for them.
    pub(super) fn failure(&self, command: &str) -> Failure {
        Failure::refused(format!(
            "{} could not check this project. To see why, run: frankenphp php-cli \
             vendor/bin/{} {command}",
            self.name, self.program
        ))
    }
}
