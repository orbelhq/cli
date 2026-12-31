use std::fs;
use std::path::Path;
use std::process::ExitStatus;
use std::sync::Arc;
use std::thread::sleep;

use super::POLL_INTERVAL;
use super::process_group::ProcessGroup;
use super::start_log::StartLog;
use crate::docker::compose_file::ComposeFile;
use crate::docker::service::Service;
use crate::docker::{LOG_FILE, compose};
use crate::failure::Failure;
use crate::watchdog::interruption::Interruption;

const PORT_TAKEN: [&str; 2] = ["address already in use", "port is already allocated"];

/// The services that `orbel docker` added. They run while this value is kept.
pub(super) struct DockerServices {
    group: ProcessGroup,
    file: ComposeFile,
}

impl DockerServices {
    /// `docker compose up` stays, so the services stop with it, even when somebody kills orbel.
    pub(super) fn start(root: &Path, log: &Arc<StartLog>) -> Result<Option<Self>, Failure> {
        let Some(file) = ComposeFile::read(root)? else {
            return Ok(None);
        };
        let names: Vec<_> = file.services().into_iter().map(Service::name).collect();

        if names.is_empty() {
            return Ok(None);
        }

        let group = ProcessGroup::start_with(log, |group| {
            // Its failure is clearer than the one of `up`.
            compose::run_in_group(root, group.id()?, &["ps"])?;
            log.write_line(&format!(
                "Starting {} in Docker. The first time, Docker downloads them.",
                names.join(" and ")
            ))?;
            group.add("docker", compose::up_command(root, &names)?)
        })?;

        Ok(Some(Self { group, file }))
    }

    pub(super) fn are_current(&mut self, root: &Path) -> Result<bool, Failure> {
        let is_same_file = ComposeFile::read(root)?.is_some_and(|file| file == self.file);

        Ok(is_same_file && self.group.exited_program()?.is_none())
    }

    /// The first time, Docker downloads the services: only their own check says when to give up.
    pub(super) fn wait_until_ready(
        &mut self,
        root: &Path,
        interruption: &Interruption,
    ) -> Result<(), Failure> {
        let mut previous = String::new();

        while !interruption.is_received() {
            if let Some(failure) = self.failure_if_stopped(root)? {
                return Err(failure);
            }

            let health = compose::run_in_group(
                root,
                self.group.id()?,
                &["ps", "--format", "{{.Service}} {{.Health}}"],
            )?;

            if self.are_ready(&health, &previous)? {
                return Ok(());
            }

            previous = health;
            sleep(POLL_INTERVAL);
        }

        Ok(())
    }

    /// Without a health check, a service only has to stay up: one that fails leaves at once.
    fn are_ready(&self, health: &str, previous: &str) -> Result<bool, Failure> {
        let services = self.file.services();
        let have = |expected: &[&str]| {
            services.iter().all(|service| {
                expected
                    .iter()
                    .any(|state| has_health(health, *service, state))
            })
        };

        if let Some(service) = services
            .iter()
            .find(|service| has_health(health, **service, "unhealthy"))
        {
            return Err(Failure::refused(format!(
                "{} does not answer. Its log is in {LOG_FILE}.",
                service.name()
            )));
        }

        Ok(have(&["healthy"]) || (have(&["healthy", ""]) && health == previous))
    }

    /// `up` ends as soon as one of the services stops.
    pub(super) fn failure_if_stopped(&mut self, root: &Path) -> Result<Option<Failure>, Failure> {
        if self.group.exited_program()?.is_none() {
            return Ok(None);
        }

        let log = fs::read(root.join(LOG_FILE)).unwrap_or_default();
        let failure = self
            .taken_port(&String::from_utf8_lossy(&log))
            .unwrap_or_else(|| {
                format!("A Docker service stopped. The reason is at the end of {LOG_FILE}.")
            });

        Ok(Some(Failure::refused(failure)))
    }

    fn taken_port(&self, log: &str) -> Option<String> {
        let refusal = log
            .lines()
            .find(|line| PORT_TAKEN.iter().any(|text| line.contains(text)))?;

        self.file.services().into_iter().find_map(|service| {
            let port = self.file.port(service)?;

            refusal.contains(&format!(":{port}")).then(|| {
                format!(
                    "Another program uses the port {port}. Write a new one for {} in \
                     compose.yaml, and the same one in the line {} of .env.",
                    service.name(),
                    service.setting_name()
                )
            })
        })
    }

    /// Even after a second Ctrl+C: cut before its end, Docker leaves the services running.
    pub(super) fn stop(self) -> Result<(), Failure> {
        let statuses = self.group.stop(|| false)?;

        if statuses.iter().all(ExitStatus::success) {
            return Ok(());
        }

        let names: Vec<_> = self
            .file
            .services()
            .into_iter()
            .map(Service::name)
            .collect();

        Err(Failure::refused(format!(
            "Docker did not say that the services stopped. When it answers again, run: docker \
             compose stop {}",
            names.join(" ")
        )))
    }
}

fn has_health(health: &str, service: Service, expected: &str) -> bool {
    health
        .lines()
        .any(|line| line.split_once(' ') == Some((service.name(), expected)))
}
