use std::io::{self, IsTerminal};
use std::path::Path;

use serde_json::Value;

use super::compose_file::{COMPOSE_FILE, ComposeFile};
use super::service::Service;
use super::{compose, write_checked};
use crate::failure::Failure;
use crate::print;
use crate::settings::Settings;

pub(super) fn ask_then_remove(root: &Path, service: Service) -> Result<(), Failure> {
    let file = show(root, service)?;
    ask(service.name())?;

    if read(root, service)? != file {
        return Err(Failure::refused(format!(
            "{COMPOSE_FILE} changed in the meantime, so nothing is removed. Try again."
        )));
    }

    remove_from(root, &file, service)
}

pub(super) fn remove(root: &Path, service: Service) -> Result<(), Failure> {
    let file = show(root, service)?;

    remove_from(root, &file, service)
}

fn show(root: &Path, service: Service) -> Result<ComposeFile, Failure> {
    let file = read(root, service)?;
    refuse_a_used_service(root, &file, service)?;
    print(&format!(
        "These lines leave {COMPOSE_FILE}:\n\n{}\n",
        file.lines_of(service)
    ))?;

    Ok(file)
}

fn remove_from(root: &Path, file: &ComposeFile, service: Service) -> Result<(), Failure> {
    let name = service.name();
    // Nothing changes when Docker is stopped.
    compose::run(root, &["ps"])?;
    let answer = if service.keeps_data() {
        let deletion = deletion_of_the_data(root, name)?;
        format!("{name} is removed. Its data stays.{deletion}\n")
    } else {
        format!("{name} is removed.\n")
    };
    let mut new_file = file.clone();
    new_file.remove(service);

    // The file first: a start that runs then sees a change, not a failure.
    write_checked(root, &new_file)?;
    compose::run_on(root, file, &["rm", "--stop", "--force", name]).map_err(|failure| {
        Failure::refused(format!(
            "{name} left {COMPOSE_FILE}, but it may still run. {failure}"
        ))
    })?;

    print(&answer)
}

/// The file may give another name to the volume, so Docker says it.
fn deletion_of_the_data(root: &Path, name: &str) -> Result<String, Failure> {
    let config = compose::run(root, &["config", "--format", "json"])?;
    let config: Value = serde_json::from_str(&config)
        .map_err(Failure::during("Cannot read the answer of Docker"))?;

    Ok(config
        .pointer(&format!("/volumes/{name}/name"))
        .and_then(Value::as_str)
        .map(|volume| format!(" To delete it for ever, run: docker volume rm {volume}"))
        .unwrap_or_default())
}

fn read(root: &Path, service: Service) -> Result<ComposeFile, Failure> {
    ComposeFile::read_if_changeable(root)?
        .filter(|file| file.services().contains(&service))
        .ok_or_else(|| {
            Failure::refused(format!(
                "orbel docker did not add {} to this project.",
                service.name()
            ))
        })
}

fn refuse_a_used_service(root: &Path, file: &ComposeFile, service: Service) -> Result<(), Failure> {
    let setting_name = service.setting_name();
    let address = Settings::read_or_example(root)?
        .value(setting_name)
        .filter(|address| Service::from_address(address) == Some(service));
    let port = file.port(service).map(|port| format!(":{port}"));
    // A port that cannot be read may be the one in use.
    let is_used = address.is_some_and(|address| port.is_none_or(|port| address.contains(&port)));

    if !is_used {
        return Ok(());
    }

    Err(Failure::refused(format!(
        "This project still uses {}. Change {setting_name} first, in .env or on your machine.",
        service.name()
    )))
}

fn ask(name: &str) -> Result<(), Failure> {
    if !io::stdin().is_terminal() {
        return Err(Failure::refused(format!(
            "Nothing changed. To accept, run: orbel docker remove {name} --yes"
        )));
    }

    print("Write yes to remove them: ")?;
    io::Write::flush(&mut io::stdout()).map_err(Failure::during("Cannot ask"))?;

    let mut answer = String::new();
    io::stdin()
        .read_line(&mut answer)
        .map_err(Failure::during("Cannot read the answer"))?;

    if answer.trim() == "yes" {
        return Ok(());
    }

    Err(Failure::refused("Nothing changed."))
}
