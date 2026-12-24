//! What `orbel new` changes in the files of a skeleton: it leaves out what serves only the repository of the skeleton,
//! lays an example over the project, and sets its database.

use std::fs;
use std::io;
use std::path::Path;

use crate::database::{Database, Edit, SQLITE_URL};

/// What only the repository of a skeleton uses: its examples with their check, and the check of its parity with the
/// skeletons of the other languages.
const LEFT_OUT: [&str; 3] = ["examples", "scripts/examples.sh", ".github/workflows/parity.yml"];

const RULES: &str = "AGENTS.md";
const MIGRATIONS: [&str; 2] = ["database/migrations", "src/database/migrations"];

/// Leaves out of the project what only the repository of the skeleton uses.
pub fn clean(folder: &Path) -> Result<(), String> {
    for path in LEFT_OUT {
        remove(&folder.join(path))?;
    }

    // Git keeps no empty folder: `scripts` stays when the skeleton has another script.
    let _ = fs::remove_dir(folder.join("scripts"));

    if folder.join(RULES).is_file() {
        rewrite(&folder.join(RULES), without_parity)?;
    }

    Ok(())
}

/// Removes a file or a folder, if it is there.
pub fn remove(path: &Path) -> Result<(), String> {
    let removed = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };

    match removed {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            Err(format!("{} could not be removed: {error}", path.display()))
        }
        _ => Ok(()),
    }
}

/// Copies the files of a folder over those of another one.
pub fn lay(from: &Path, to: &Path) -> Result<(), String> {
    copy(from, to).map_err(|error| format!("{} could not be copied: {error}", from.display()))
}

fn copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;

    for entry in fs::read_dir(from)? {
        let (source, target) = {
            let entry = entry?;
            (entry.path(), to.join(entry.file_name()))
        };

        if source.is_dir() {
            copy(&source, &target)?;
        } else {
            fs::copy(source, target)?;
        }
    }

    Ok(())
}

/// Writes the address of the database in `.env.example`, its driver in the code and its SQL in the migrations.
pub fn set_database(folder: &Path, database: &Database) -> Result<(), String> {
    if let Some(url) = database.url {
        let (from, to) = (format!("DATABASE_URL={SQLITE_URL}"), format!("DATABASE_URL={url}"));

        replace(folder, ".env.example", &from, &to)?;
    }

    for Edit { file, from, to } in database.edits {
        replace(folder, file, from, to)?;
    }

    MIGRATIONS
        .iter()
        .try_for_each(|migrations| translate(&folder.join(migrations), database))
}

/// Replaces a text that a file of the skeleton must hold: without it, the project would keep `SQLite` in silence.
fn replace(folder: &Path, file: &str, from: &str, to: &str) -> Result<(), String> {
    let path = folder.join(file);

    if fs::read_to_string(&path).is_ok_and(|text| text.contains(from)) {
        return rewrite(&path, |text| text.replace(from, to));
    }

    Err(format!(
        "{file} does not hold {from}: set the database as README.md says, under \"The Database\""
    ))
}

/// Writes the migrations of a folder, if it is there, in the SQL of the database.
fn translate(migrations: &Path, database: &Database) -> Result<(), String> {
    let Ok(entries) = fs::read_dir(migrations) else {
        return Ok(());
    };

    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|extension| extension == "sql"))
        .try_for_each(|path| rewrite(&path, |text| in_sql_of(database, text)))
}

/// The SQL of a migration in that of the database. Its comments stay as they are.
fn in_sql_of(database: &Database, text: &str) -> String {
    text.split_inclusive('\n')
        .map(|line| {
            let pairs = if line.starts_with("--") { &[] } else { database.sql };

            pairs
                .iter()
                .fold(line.to_owned(), |line, (from, to)| line.replace(from, to))
        })
        .collect()
}

fn rewrite(path: &Path, change: impl Fn(&str) -> String) -> Result<(), String> {
    fs::read_to_string(path)
        .and_then(|text| fs::write(path, change(&text)))
        .map_err(|error| format!("{} could not be written: {error}", path.display()))
}

/// The rules of a project: without the section `Parity`, the step that checks it, and the command of the examples.
fn without_parity(rules: &str) -> String {
    let mut kept = String::new();
    let (mut section, mut step, mut skipped) = ("", 0, false);

    for line in rules.split_inclusive('\n') {
        if line.starts_with("## ") {
            (section, step, skipped) = (line.trim_end(), 0, false);
        }

        let text = numbered(line).filter(|_| section == "## Before you hand back");

        if let Some(text) = text {
            skipped = text.starts_with("Check the parity");
            step += u8::from(!skipped);
        }

        if section == "## Parity" || skipped || is_command_of_examples(line) {
            continue;
        }

        match text {
            Some(text) => kept.extend([&step.to_string(), ". ", text]),
            None => kept.push_str(line),
        }
    }

    kept
}

/// The text of a step, `2. Run the tests`, without its number.
fn numbered(line: &str) -> Option<&str> {
    let (number, text) = line.split_once(". ")?;

    number.parse::<u8>().is_ok().then_some(text)
}

fn is_command_of_examples(line: &str) -> bool {
    line.starts_with('|') && line.contains("scripts/examples.sh")
}

#[cfg(test)]
mod tests {
    use super::{in_sql_of, without_parity};
    use crate::database::GO;

    #[test]
    fn the_rules_lose_what_speaks_of_the_parity() {
        let rules = "# Rules\n\n| Check | `orbel check` |\n| Examples | `sh scripts/examples.sh` |\n\n\
            ## Parity\n\nFor the skeleton.\n\n- One table.\n\n## Where code goes\n\n1. Here.\n\n\
            ## Before you hand back\n\n1. Read it.\n2. Check the parity: it matches\n   the others.\n\
            3. Run the check\n   again.\n4. Report.\n\n## End\n";

        assert_eq!(
            without_parity(rules),
            "# Rules\n\n| Check | `orbel check` |\n\n## Where code goes\n\n1. Here.\n\n\
            ## Before you hand back\n\n1. Read it.\n2. Run the check\n   again.\n3. Report.\n\n## End\n"
        );
    }

    #[test]
    fn the_rules_without_parity_stay_as_they_are() {
        let rules = "# Rules\r\n\r\n## Before you hand back\r\n\r\n1. Read it.\r\n2. Report.\r\n";

        assert_eq!(without_parity(rules), rules);
    }

    #[test]
    fn the_migrations_are_written_in_the_sql_of_the_server() {
        let sql = "-- \"id\"\n    id INTEGER PRIMARY KEY AUTOINCREMENT,\n    \"lines\" TEXT,\n    lines TEXT,\n";
        let written: Vec<String> = GO.iter().map(|database| in_sql_of(database, sql)).collect();

        assert_eq!(
            written,
            [
                "-- \"id\"\n    id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY,\n    \
                    \"lines\" TEXT,\n    lines TEXT,\n",
                "-- \"id\"\n    id BIGINT AUTO_INCREMENT PRIMARY KEY,\n    `lines` TEXT,\n    `lines` TEXT,\n"
            ]
        );
    }
}
