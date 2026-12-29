use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use super::start_log::StartLog;
use crate::failure::Failure;
use crate::project::Project;
use crate::settings::{Settings, parse_setting};

const AUTH_KEY: &str = "AUTH_KEY";
const ENVIRONMENT: &str = "ENVIRONMENT";

pub(super) fn prepare(project: &Project, log: &StartLog) -> Result<Settings, Failure> {
    let file = project.root.join(".env");
    let example = read_if_present(&project.root.join(".env.example"))?.unwrap_or_default();

    match read_if_present(&file)? {
        None => {
            write(&file, &new_env_file(&example, &random_key()?))?;
            log.write_line("The settings of your machine are in .env.")?;
        }
        Some(current) => {
            let completed = complete_env_file(&current, &example, &random_key()?);

            if completed != current {
                write(&file, &completed)?;
                log.write_line("New settings were added to .env.")?;
            }
        }
    }

    let settings = project.settings()?;
    create_database(project, &settings)?;

    Ok(settings)
}

fn new_env_file(example: &str, key: &str) -> String {
    with_setting(&with_setting(example, ENVIRONMENT, "local"), AUTH_KEY, key)
}

fn complete_env_file(current: &str, example: &str, key: &str) -> String {
    let mut text = current.to_owned();

    for (name, value) in example.lines().filter_map(parse_setting) {
        if value_of(&text, name).is_none() {
            text = with_setting(&text, name, value);
        }
    }

    if value_of(&text, AUTH_KEY).is_none_or(str::is_empty) {
        text = with_setting(&text, AUTH_KEY, key);
    }

    text
}

fn value_of<'text>(text: &'text str, name: &str) -> Option<&'text str> {
    text.lines()
        .filter_map(parse_setting)
        .find(|(found, _)| *found == name)
        .map(|(_, value)| value)
}

fn with_setting(text: &str, name: &str, value: &str) -> String {
    let line = format!("{name}={value}");
    let is_written = value_of(text, name).is_some();
    let lines = text.lines().map(|old| match parse_setting(old) {
        Some((found, _)) if found == name => line.as_str(),
        _ => old,
    });
    let added = (!is_written).then_some(line.as_str());

    lines.chain(added).flat_map(|line| [line, "\n"]).collect()
}

fn random_key() -> Result<String, Failure> {
    let half = || random_number().map_err(Failure::during("Cannot make a random key"));

    Ok(format!("{:032x}{:032x}", half()?, half()?))
}

fn random_number() -> io::Result<u128> {
    let mut bytes = [0_u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;

    Ok(u128::from_ne_bytes(bytes))
}

fn read_if_present(path: &Path) -> Result<Option<String>, Failure> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Failure::during(format!("Cannot read {}", path.display()))(
            error,
        )),
    }
}

/// The file holds a secret, so only its owner reads it.
fn write(path: &Path, text: &str) -> Result<(), Failure> {
    OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .and_then(|mut file| file.write_all(text.as_bytes()))
        .map_err(Failure::during(format!("Cannot write {}", path.display())))
}

fn create_database(project: &Project, settings: &Settings) -> Result<(), Failure> {
    let address = settings.value("DATABASE_URL").unwrap_or_default();

    let Some(path) = address
        .strip_prefix("sqlite:")
        .map(|path| project.root.join(path))
    else {
        return Ok(());
    };

    path.parent()
        .map_or(Ok(()), fs::create_dir_all)
        .and_then(|()| OpenOptions::new().append(true).create(true).open(&path))
        .map(drop)
        .map_err(Failure::during(format!(
            "Cannot create the database {}",
            path.display()
        )))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXAMPLE: &str =
        "# Your machine.\nENVIRONMENT=production\nPORT=8000\nAUTH_KEY=\n# REDIS_URL=\n";

    #[test]
    fn the_first_file_is_the_example_on_a_local_machine() {
        assert_eq!(
            new_env_file(EXAMPLE, "key"),
            "# Your machine.\nENVIRONMENT=local\nPORT=8000\nAUTH_KEY=key\n# REDIS_URL=\n"
        );
    }

    #[test]
    fn a_project_without_example_gets_what_a_machine_needs() {
        assert_eq!(new_env_file("", "key"), "ENVIRONMENT=local\nAUTH_KEY=key\n");
    }

    #[test]
    fn a_new_setting_is_added_and_the_others_stay() {
        assert_eq!(
            complete_env_file("PORT=9000\nAUTH_KEY=mine", EXAMPLE, "key"),
            "PORT=9000\nAUTH_KEY=mine\nENVIRONMENT=production\n"
        );
    }

    #[test]
    fn a_complete_file_does_not_change() {
        let current = new_env_file(EXAMPLE, "key");

        assert_eq!(complete_env_file(&current, EXAMPLE, "other"), current);
    }

    #[test]
    fn an_empty_key_is_filled() {
        assert_eq!(
            complete_env_file("AUTH_KEY=\n", "", "key"),
            "AUTH_KEY=key\n"
        );
    }

    #[test]
    fn two_keys_are_never_the_same() {
        assert_ne!(random_key().unwrap(), random_key().unwrap());
        assert_eq!(random_key().unwrap().len(), 64);
    }
}
