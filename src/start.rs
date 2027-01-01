mod available_update;
mod docker_services;
mod linked_env;
mod local_settings;
mod log_line;
mod next_step;
mod ports;
mod process_group;
mod server_check;
mod snapshot;
mod start_log;

use std::net::{Ipv4Addr, TcpStream};
use std::process::Command;
use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;

use crate::watchdog::interruption::Interruption;
use docker_services::DockerServices;
use next_step::NextStep;
use ports::Ports;
use process_group::ProcessGroup;
use snapshot::Snapshot;
use start_log::StartLog;

use crate::failure::Failure;
use crate::program;
use crate::project::Project;

const POLL_INTERVAL: Duration = Duration::from_millis(300);

enum StopReason {
    Interrupted,
    FilesChanged,
}

struct StartCommand<'project> {
    project: &'project Project,
    log: Arc<StartLog>,
    interruption: Interruption,
    ports: Option<Ports>,
    docker_services: Option<DockerServices>,
    snapshot: Snapshot,
}

pub(crate) fn start(project: &Project) -> Result<(), Failure> {
    let mut start = StartCommand {
        project,
        log: Arc::new(StartLog::open(&project.root)?),
        interruption: Interruption::listen()?,
        ports: None,
        docker_services: None,
        snapshot: Snapshot::take(&project.root),
    };

    available_update::write(&start.log);
    let result = start.run_until_interrupted();
    let stopped = start.stop_docker_services();
    let result = match (result, stopped) {
        (Err(failure), Err(stop_failure)) => {
            Err(Failure::refused(format!("{failure}\n{stop_failure}")))
        }
        (result, stopped) => result.and(stopped),
    };

    if let Err(failure) = &result {
        start.log.write_failure(failure)?;
    }

    result
}

impl StartCommand<'_> {
    fn run_until_interrupted(&mut self) -> Result<(), Failure> {
        let mut stop_reason = self.run()?;

        while let StopReason::FilesChanged = stop_reason {
            self.log.write_line("A file changed: starting again.")?;

            // After the first start, a mistake waits for its correction.
            stop_reason = match self.run() {
                Ok(stop_reason) => stop_reason,
                Err(failure) => self.wait_for_a_change(&failure)?,
            };
        }

        Ok(())
    }

    fn run(&mut self) -> Result<StopReason, Failure> {
        self.snapshot = Snapshot::take(&self.project.root);
        let settings = local_settings::prepare(self.project, &self.log)?;
        self.ports = Some(Ports::reserve(&settings, self.ports.take())?);
        // The settings that were just written are not a change.
        self.snapshot = Snapshot::take(&self.project.root);
        let started = self.start_docker_services();

        // Ctrl+C may also cut Docker, whose failure then says nothing.
        if self.interruption.is_received() {
            return Ok(StopReason::Interrupted);
        }

        started?;

        server_check::refuse_a_silent_server(&settings)?;

        match self.migrate()? {
            Some(stop_reason) => Ok(stop_reason),
            None => self.serve(),
        }
    }

    fn start_docker_services(&mut self) -> Result<(), Failure> {
        let root = &self.project.root;

        if let Some(services) = &mut self.docker_services
            && !services.are_current(root)?
        {
            self.stop_docker_services()?;
        }

        if self.docker_services.is_none() {
            self.docker_services = DockerServices::start(root, &self.log)?;
        }

        self.docker_services.as_mut().map_or(Ok(()), |services| {
            services.wait_until_ready(root, &self.interruption)
        })
    }

    fn docker_failure(&mut self) -> Result<Option<Failure>, Failure> {
        self.docker_services.as_mut().map_or(Ok(None), |services| {
            services.failure_if_stopped(&self.project.root)
        })
    }

    fn stop_docker_services(&mut self) -> Result<(), Failure> {
        self.docker_services
            .take()
            .map_or(Ok(()), DockerServices::stop)
    }

    fn migrate(&self) -> Result<Option<StopReason>, Failure> {
        let mut group =
            ProcessGroup::start(&self.log, vec![("migrate", self.command("migrate")?)])?;

        let exited = loop {
            let exited = group.exited_program()?;

            if exited.is_some() || self.interruption.is_received() {
                break exited;
            }

            sleep(POLL_INTERVAL);
        };

        group.stop(|| self.interruption.is_repeated())?;

        match exited {
            None => Ok(Some(StopReason::Interrupted)),
            Some(exited) if exited.status.success() => Ok(None),
            Some(exited) => Err(exited.failure()),
        }
    }

    fn serve(&mut self) -> Result<StopReason, Failure> {
        let commands = vec![
            ("serve", self.command("serve")?),
            ("worker", self.command("worker")?),
        ];
        let mut group = ProcessGroup::start(&self.log, commands)?;
        let mut next_step = None;

        let stop_reason = loop {
            if let Some(exited) = group.exited_program()? {
                break Err(exited.failure());
            }

            if let Some(stop_reason) = self.stop_reason() {
                break Ok(stop_reason);
            }

            if let Some(failure) = self.docker_failure()? {
                break Err(failure);
            }

            if next_step.is_none() && self.show_address()? {
                next_step = Some(NextStep::ask(self.project, &self.log));
            }

            sleep(POLL_INTERVAL);
        };

        // An answer that comes while the programs stop would be out of date.
        drop(next_step);
        group.stop(|| self.interruption.is_repeated())?;

        stop_reason
    }

    fn command(&self, name: &str) -> Result<Command, Failure> {
        let mut command = program::kernel_command(self.project, &[name.into()])?;
        command.envs(self.ports.iter().flat_map(Ports::environment_variables));
        command.envs(program::public_address::missing(
            self.project,
            &self.api_port().to_string(),
        )?);

        Ok(command)
    }

    fn api_port(&self) -> u16 {
        self.ports.as_ref().map_or(0, Ports::api_port)
    }

    fn stop_reason(&self) -> Option<StopReason> {
        if self.interruption.is_received() {
            return Some(StopReason::Interrupted);
        }

        (Snapshot::take(&self.project.root) != self.snapshot).then_some(StopReason::FilesChanged)
    }

    fn show_address(&self) -> Result<bool, Failure> {
        let port = self.api_port();
        let is_open = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_ok();

        if is_open {
            self.log.write_line(&format!(
                "Your API is at http://localhost:{port}. Ctrl+C stops it."
            ))?;
        }

        Ok(is_open)
    }

    fn wait_for_a_change(&self, failure: &Failure) -> Result<StopReason, Failure> {
        self.log
            .write_line(&format!("{failure} Waiting for a change."))?;

        loop {
            if let Some(stop_reason) = self.stop_reason() {
                return Ok(stop_reason);
            }

            sleep(POLL_INTERVAL);
        }
    }
}
