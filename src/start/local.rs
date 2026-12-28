//! What a machine needs before the first start. No other command creates these files.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use super::journal::Journal;
use crate::failure::Failure;
use crate::project::Project;
use crate::settings::{Settings, setting};

const KEY: &str = "AUTH_KEY";
const PLACE: &str = "ENVIRONMENT";

/// Writes the settings that are missing in `.env`, then the empty file of a SQLite database.
pub(super) fn prepare(project: &Project, journal: &Journal) -> Result<Settings, Failure> {
    let file = project.root.join(".env");
    let example = existing(&project.root.join(".env.example"))?.unwrap_or_default();

    match existing(&file)? {
        None => {
            write(&file, &first(&example, &random_key()?))?;
            journal.say("The settings of your machine are in .env.")?;
        }
        Some(current) => {
            let completed = completed(&current, &example, &random_key()?);

            if completed != current {
                write(&file, &completed)?;
                journal.say("New settings were added to .env.")?;
            }
        }
    }

    let settings = project.settings()?;
    create_database(project, &settings)?;

    Ok(settings)
}

/// The first `.env`: the example, on the machine of a developer, with a key of its own.
fn first(example: &str, key: &str) -> String {
    with(&with(example, PLACE, "local"), KEY, key)
}

/// Adds the settings that came in the example since the first start, and a key when there is none.
fn completed(current: &str, example: &str, key: &str) -> String {
    let mut text = current.to_owned();

    for (name, value) in example.lines().filter_map(setting) {
        if value_of(&text, name).is_none() {
            text = with(&text, name, value);
        }
    }

    if value_of(&text, KEY).is_none_or(str::is_empty) {
        text = with(&text, KEY, key);
    }

    text
}

fn value_of<'text>(text: &'text str, name: &str) -> Option<&'text str> {
    text.lines()
        .filter_map(setting)
        .find(|(found, _)| *found == name)
        .map(|(_, value)| value)
}

/// Gives a setting its value, on its own line when it has one, or at the end.
fn with(text: &str, name: &str, value: &str) -> String {
    let line = format!("{name}={value}");
    let is_written = value_of(text, name).is_some();
    let lines = text.lines().map(|old| match setting(old) {
        Some((found, _)) if found == name => line.as_str(),
        _ => old,
    });
    let added = (!is_written).then_some(line.as_str());

    lines.chain(added).flat_map(|line| [line, "\n"]).collect()
}

fn random_key() -> Result<String, Failure> {
    let half = || random().map_err(Failure::during("Cannot make a random key"));

    Ok(format!("{:032x}{:032x}", half()?, half()?))
}

fn random() -> io::Result<u128> {
    let mut bytes = [0_u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;

    Ok(u128::from_ne_bytes(bytes))
}

fn existing(path: &Path) -> Result<Option<String>, Failure> {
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
            first(EXAMPLE, "key"),
            "# Your machine.\nENVIRONMENT=local\nPORT=8000\nAUTH_KEY=key\n# REDIS_URL=\n"
        );
    }

    #[test]
    fn a_project_without_example_gets_what_a_machine_needs() {
        assert_eq!(first("", "key"), "ENVIRONMENT=local\nAUTH_KEY=key\n");
    }

    #[test]
    fn a_new_setting_is_added_and_the_others_stay() {
        assert_eq!(
            completed("PORT=9000\nAUTH_KEY=mine", EXAMPLE, "key"),
            "PORT=9000\nAUTH_KEY=mine\nENVIRONMENT=production\n"
        );
    }

    #[test]
    fn a_complete_file_does_not_change() {
        let current = first(EXAMPLE, "key");

        assert_eq!(completed(&current, EXAMPLE, "other"), current);
    }

    #[test]
    fn an_empty_key_is_filled() {
        assert_eq!(completed("AUTH_KEY=\n", "", "key"), "AUTH_KEY=key\n");
    }

    #[test]
    fn two_keys_are_never_the_same() {
        assert_ne!(random_key().unwrap(), random_key().unwrap());
        assert_eq!(random_key().unwrap().len(), 64);
    }
}
