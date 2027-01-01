pub(crate) mod compose;
pub(crate) mod compose_file;
mod free_port;
mod production;
mod project_name;
mod removal;
pub(crate) mod service;
mod shell;

use std::ffi::OsString;
use std::path::Path;

use compose_file::{COMPOSE_FILE, ComposeFile};
use free_port::free_port;
use project_name::unique_name;
use service::Service;

use crate::failure::Failure;
use crate::print;
use crate::project::Project;
use crate::settings::{Setting, Settings, lines_of};

/// What Docker says, too long for the terminal.
pub(crate) const LOG_FILE: &str = ".orbel/docker.log";
const USAGE: &str = "\
Write one of these lines:
orbel docker init --with postgresql,redis
orbel docker init --production
orbel docker add postgresql
orbel docker remove postgresql
orbel docker shell postgresql";

pub(crate) fn run(project: &Project, arguments: &[OsString]) -> Result<(), Failure> {
    let words: Vec<_> = arguments
        .iter()
        .map(|word| word.to_string_lossy())
        .collect();
    let words: Vec<_> = words.iter().map(AsRef::as_ref).collect();
    let root = &project.root;

    match *words {
        ["init"] => print(&init(root, &[])?),
        ["init", "--with", names] => print(&init(root, &parse_list(names)?)?),
        ["init", "--production"] => print(&production::init(root, &used_services(root)?)?),
        ["add", name] => print(&add(root, Service::parse(name)?)?),
        ["remove", name] => removal::ask_then_remove(root, Service::parse(name)?),
        ["remove", name, "--yes"] | ["remove", "--yes", name] => {
            removal::remove(root, Service::parse(name)?)
        }
        ["shell", name] => shell::open(root, Service::parse(name)?),
        _ => Err(Failure::WrongUsage(USAGE.to_owned())),
    }
}

fn parse_list(names: &str) -> Result<Vec<Service>, Failure> {
    names.split(',').map(Service::parse).collect()
}

fn init(root: &Path, named: &[Service]) -> Result<String, Failure> {
    if ComposeFile::read_if_changeable(root)?.is_some() {
        return Err(Failure::refused(format!(
            "{COMPOSE_FILE} is already there. To add a service, run: orbel docker add postgresql"
        )));
    }

    let mut services = used_services(root)?;
    services.extend(named);
    services.sort_by_key(|service| service.name());
    services.dedup();

    if services.is_empty() {
        return Err(Failure::WrongUsage(
            "This project uses no service that Docker can run. Name one: orbel docker init --with \
             postgresql"
                .to_owned(),
        ));
    }

    let name = unique_name(root)?;
    add_all(root, ComposeFile::new(&name), &services)
}

fn add(root: &Path, service: Service) -> Result<String, Failure> {
    let file = match ComposeFile::read_if_changeable(root)? {
        Some(file) => file,
        None => ComposeFile::new(&unique_name(root)?),
    };

    if file.services().contains(&service) {
        return Err(Failure::refused(format!(
            "{} is already in {COMPOSE_FILE}.",
            service.name()
        )));
    }

    add_all(root, file, &[service])
}

fn add_all(root: &Path, mut file: ComposeFile, services: &[Service]) -> Result<String, Failure> {
    refuse_two_databases(&[&file.services(), services].concat())?;

    let addresses = add_with_free_ports(&mut file, services)?;
    write_checked(root, &file)?;

    let data = if services.iter().any(|service| service.is_database()) {
        "The data of the database that you use now does not follow.\n"
    } else {
        ""
    };

    Ok(format!(
        "{COMPOSE_FILE} is ready. orbel start starts its services, and stops them.\nTo use them, \
         write in .env:\n\n{}\n\n{data}",
        lines_of(&addresses)
    ))
}

/// Gives the addresses of the services. Nothing is there to break, so Docker is not needed yet.
pub(crate) fn write_for_a_new_project(
    root: &Path,
    services: &[Service],
) -> Result<Vec<Setting>, Failure> {
    let mut file = ComposeFile::new(&unique_name(root)?);
    let addresses = add_with_free_ports(&mut file, services)?;
    file.write(root)?;

    Ok(addresses)
}

fn add_with_free_ports(
    file: &mut ComposeFile,
    services: &[Service],
) -> Result<Vec<Setting>, Failure> {
    services
        .iter()
        .map(|service| {
            let port = free_port(file)?;
            file.add(*service, port);

            Ok(service.setting(port))
        })
        .collect()
}

/// Docker reads the file first, so a mistake never replaces the one of the project.
fn write_checked(root: &Path, file: &ComposeFile) -> Result<(), Failure> {
    compose::run_on(root, file, &["config", "--quiet"]).map_err(|failure| {
        Failure::refused(format!(
            "{COMPOSE_FILE} stays as it is, because this change would break it. {failure}"
        ))
    })?;

    file.write(root)
}

fn refuse_two_databases(services: &[Service]) -> Result<(), Failure> {
    let databases: Vec<_> = services
        .iter()
        .filter(|service| service.is_database())
        .map(|service| service.name())
        .collect();

    match *databases {
        [first, second, ..] => Err(Failure::refused(format!(
            "A project has one database, so {first} and {second} cannot be together."
        ))),
        _ => Ok(()),
    }
}

fn used_services(root: &Path) -> Result<Vec<Service>, Failure> {
    let settings = Settings::read_or_example(root)?;

    Ok(["DATABASE_URL", "REDIS_URL", "MEMCACHED_URL"]
        .iter()
        .filter_map(|name| settings.value(name))
        .filter_map(|address| Service::from_address(&address))
        .collect())
}
