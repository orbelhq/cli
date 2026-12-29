use std::io::{self, IsTerminal};
use std::os::unix::process::CommandExt;
use std::path::Path;

use super::compose;
use super::compose_file::{COMPOSE_FILE, ComposeFile};
use super::service::Service;
use crate::failure::Failure;
use crate::print;

pub(super) fn open(root: &Path, service: Service) -> Result<(), Failure> {
    let name = service.name();
    let client = service.client_command();

    if !ComposeFile::read(root)?.is_some_and(|file| file.services().contains(&service)) {
        return Err(Failure::refused(format!(
            "{name} is not in {COMPOSE_FILE}. To add it, run: orbel docker add {name}"
        )));
    }

    if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
        return Err(Failure::refused(format!(
            "This command needs a terminal. Without one, run: docker compose exec -T {name} \
             {client}"
        )));
    }

    refuse_a_stopped_service(root, name)?;
    print(&format!(
        "You are in {name}. Write \"{client}\" to talk to it, and \"exit\" to leave.\n"
    ))?;

    Err(compose::start_failure(
        &compose::command(root, &["exec", name, "sh"])?.exec(),
    ))
}

fn refuse_a_stopped_service(root: &Path, name: &str) -> Result<(), Failure> {
    let running = compose::run(root, &["ps", "--services", "--status", "running"])?;
    let running: Vec<_> = running.lines().filter(|line| !line.is_empty()).collect();

    if running.contains(&name) {
        return Ok(());
    }

    let others = if running.is_empty() {
        "No service runs".to_owned()
    } else {
        format!("These services run: {}", running.join(", "))
    };

    Err(Failure::refused(format!(
        "{name} does not run. {others}. To start those of the project, run: orbel start"
    )))
}
