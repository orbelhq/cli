use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use super::linked_env::{MissingLines, leaves_the_project};
use super::start_log::StartLog;
use crate::failure::Failure;
use crate::project::Project;
use crate::random::random_key;
use crate::settings::{Settings, parse_setting, value_of, with_setting};

const KEYS: [&str; 3] = ["AUTH_KEY", "ENCRYPTION_KEY", "WEBHOOK_SENDING_KEY"];
const ENVIRONMENT: &str = "ENVIRONMENT";
const DOCUMENTATION: &str = "OPENAPI";

pub(super) fn prepare(project: &Project, log: &StartLog) -> Result<Settings, Failure> {
    let file = project.root.join(".env");
    let example = read_if_present(&project.root.join(".env.example"))?.unwrap_or_default();
    let keys = random_keys()?;
    let current = read_if_present(&file)?;
    let completed = current.as_deref().map_or_else(
        || new_env_file(&example, &keys),
        |current| complete_env_file(current, &example, &keys),
    );

    if current.as_ref() != Some(&completed) {
        if leaves_the_project(&file, &project.root)? {
            let missing = MissingLines::new(current.as_deref(), &completed);
            missing.show()?;
            return Err(missing.failure());
        }

        write(&file, &completed)?;
        log.write_line(if current.is_some() {
            "New settings were added to .env."
        } else {
            "The settings of your machine are in .env."
        })?;
    }

    let settings = project.settings()?;
    create_database(project, &settings)?;

    Ok(settings)
}

fn new_env_file(example: &str, keys: &[(&str, String)]) -> String {
    let mut text = with_setting(example, ENVIRONMENT, "local");

    if value_of(&text, DOCUMENTATION).is_none_or(str::is_empty) {
        text = with_setting(&text, DOCUMENTATION, "public");
    }

    keys.iter()
        .fold(text, |text, (name, key)| with_setting(&text, name, key))
}

fn complete_env_file(current: &str, example: &str, keys: &[(&str, String)]) -> String {
    let mut text = current.to_owned();

    for (name, value) in example.lines().filter_map(parse_setting) {
        if value_of(&text, name).is_none() {
            text = with_setting(&text, name, value);
        }
    }

    for (name, key) in keys {
        if value_of(&text, name).is_none_or(str::is_empty) {
            text = with_setting(&text, name, key);
        }
    }

    text
}

fn random_keys() -> Result<Vec<(&'static str, String)>, Failure> {
    KEYS.into_iter()
        .map(|name| Ok((name, random_key()?)))
        .collect::<io::Result<_>>()
        .map_err(Failure::during("Cannot make a random key"))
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

    fn keys(value: &str) -> [(&'static str, String); 3] {
        KEYS.map(|name| (name, value.to_owned()))
    }

    #[test]
    fn the_first_file_is_the_example_on_a_local_machine() {
        assert_eq!(
            new_env_file(EXAMPLE, &keys("key")),
            "# Your machine.\nENVIRONMENT=local\nPORT=8000\nAUTH_KEY=key\n# REDIS_URL=\n\
             OPENAPI=public\nENCRYPTION_KEY=key\nWEBHOOK_SENDING_KEY=key\n"
        );
    }

    #[test]
    fn a_project_without_example_gets_what_a_machine_needs() {
        assert_eq!(
            new_env_file("", &keys("key")),
            "ENVIRONMENT=local\nOPENAPI=public\nAUTH_KEY=key\nENCRYPTION_KEY=key\n\
             WEBHOOK_SENDING_KEY=key\n"
        );
    }

    #[test]
    fn the_documentation_stays_closed_when_the_example_closes_it() {
        let text = new_env_file("OPENAPI=off\n", &keys("key"));

        assert!(text.starts_with("OPENAPI=off\nENVIRONMENT=local\nAUTH_KEY"));
    }

    #[test]
    fn an_empty_line_of_the_example_opens_the_documentation() {
        assert!(new_env_file("OPENAPI=\n", &keys("key")).starts_with("OPENAPI=public\n"));
    }

    #[test]
    fn a_new_setting_is_added_and_the_others_stay() {
        assert_eq!(
            complete_env_file("PORT=9000\nAUTH_KEY=mine", EXAMPLE, &keys("key")),
            "PORT=9000\nAUTH_KEY=mine\nENVIRONMENT=production\nENCRYPTION_KEY=key\n\
             WEBHOOK_SENDING_KEY=key\n"
        );
    }

    #[test]
    fn a_complete_file_does_not_change() {
        let current = new_env_file(EXAMPLE, &keys("key"));

        assert_eq!(
            complete_env_file(&current, EXAMPLE, &keys("other")),
            current
        );
    }

    #[test]
    fn an_empty_key_is_filled() {
        assert_eq!(
            complete_env_file(
                "AUTH_KEY=\nENCRYPTION_KEY=\nWEBHOOK_SENDING_KEY=\n",
                "",
                &keys("key")
            ),
            "AUTH_KEY=key\nENCRYPTION_KEY=key\nWEBHOOK_SENDING_KEY=key\n"
        );
    }

    #[test]
    fn a_key_written_after_its_empty_line_is_enough() {
        let current = "AUTH_KEY=\nENCRYPTION_KEY=mine\nWEBHOOK_SENDING_KEY=mine\nAUTH_KEY=mine\n";

        assert_eq!(complete_env_file(current, "", &keys("key")), current);
    }

    #[test]
    fn each_name_has_its_own_key() {
        let keys = random_keys().unwrap();

        assert_ne!(keys[0].1, keys[1].1);
    }
}
