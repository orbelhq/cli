use super::migrations::{Migrations, NewMigration};
use super::setting_files::{EXAMPLE, SettingFiles, already_says};
use crate::failure::Failure;
use crate::project::Project;

const PREFIX: &str = "API_KEY_PREFIX";
const TABLES: [&str; 2] = ["api_keys", "signature_nonces"];

/// The lengths that the core accepts.
const SHORTEST_PREFIX: usize = 2;
const LONGEST_PREFIX: usize = 20;

/// The prefix comes first: without a table, the same command finishes the work.
pub(super) fn turn_on(project: &Project) -> Result<String, Failure> {
    let files = SettingFiles::read(project)?;

    for (_, value) in files.values(PREFIX) {
        refuse_a_wrong_prefix(value)?;
    }

    let prefix = files.values(PREFIX).next().map_or_else(
        || prefix_from_folder(project),
        |(_, value)| value.to_owned(),
    );
    let is_chosen = files.example_says(PREFIX);
    let migrations = missing_migrations(project)?;

    if is_chosen && migrations.is_empty() {
        return Err(already_says(EXAMPLE, PREFIX, &prefix));
    }

    let mut answer = String::new();

    if !is_chosen {
        answer += &files.add(PREFIX, &prefix)?;
    }
    for migration in migrations {
        answer += &migration.write()?;
    }

    Ok(answer)
}

fn missing_migrations(project: &Project) -> Result<Vec<NewMigration<'_>>, Failure> {
    let migrations = Migrations::new(project);
    let mut missing = Vec::new();

    for table in TABLES {
        if migrations.file_that_creates(table)?.is_none() {
            missing.push(migrations.prepare(table)?);
        }
    }

    Ok(missing)
}

fn refuse_a_wrong_prefix(prefix: &str) -> Result<(), Failure> {
    let is_accepted = (SHORTEST_PREFIX..=LONGEST_PREFIX).contains(&prefix.len())
        && prefix.starts_with(|first: char| first.is_ascii_lowercase())
        && prefix
            .bytes()
            .all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit());

    if is_accepted {
        return Ok(());
    }

    Err(Failure::refused(format!(
        "{PREFIX} is \"{prefix}\". Write {SHORTEST_PREFIX} to {LONGEST_PREFIX} lowercase letters \
         or digits, first a letter."
    )))
}

fn prefix_from_folder(project: &Project) -> String {
    let folder = project.root.file_name().unwrap_or_default();

    prefix_from(&folder.to_string_lossy())
}

fn prefix_from(folder: &str) -> String {
    let prefix: String = folder
        .to_lowercase()
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .skip_while(char::is_ascii_digit)
        .take(LONGEST_PREFIX)
        .collect();

    if prefix.len() < SHORTEST_PREFIX {
        "app".to_owned()
    } else {
        prefix
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_core_accepts_the_prefix_from_every_folder() {
        let names = [
            ("Ma boutique", "maboutique"),
            ("shop-2", "shop2"),
            ("3d-shop", "dshop"),
            ("go", "go"),
            ("a", "app"),
            ("2026", "app"),
            ("été", "app"),
            ("", "app"),
            ("abcdefghijklmnopqrst", "abcdefghijklmnopqrst"),
            ("abcdefghijklmnopqrstu", "abcdefghijklmnopqrst"),
        ];

        for (folder, prefix) in names {
            assert_eq!(prefix_from(folder), prefix);
            assert!(refuse_a_wrong_prefix(prefix).is_ok());
        }
    }

    #[test]
    fn refuses_a_prefix_that_the_core_refuses() {
        for prefix in [
            "a",
            "Acme",
            "acme-shop",
            "2acme",
            "acm\u{e9}",
            "abcdefghijklmnopqrstu",
        ] {
            assert!(refuse_a_wrong_prefix(prefix).is_err(), "{prefix}");
        }
    }
}
