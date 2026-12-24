//! `orbel new <name> [--lang=php|go|node|rust|kotlin]`: creates a project from the skeleton of its language.

use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

use crate::language::{self, Language};
use crate::output::{quote, Output};
use crate::{FAILURE, SUCCESS, USAGE};

pub fn run(args: &[String], output: &Output) -> u8 {
    let (name, language) = match read(args) {
        Ok(request) => request,
        Err((message, code)) => return output.error(&message, code),
    };

    if !create(language.create, name) {
        let message = format!(
            "{} could not create the project: read its message above",
            language.create[0]
        );

        return output.error(&message, FAILURE);
    }

    if let Err(error) = prepare(Path::new(name), language) {
        return output.error(&format!("The project is created, but {error}"), FAILURE);
    }

    if args.iter().any(|arg| arg == "--git") && !start_git(Path::new(name)) {
        return output.error(
            "The project is ready, but Git could not create its first commit",
            FAILURE,
        );
    }

    created(name, language, output)
}

fn created(name: &str, language: &Language, output: &Output) -> u8 {
    if output.json {
        println!(
            "{{\"created\":{},\"language\":{},\"start\":{}}}",
            quote(name),
            quote(language.name),
            quote(language.start)
        );
    } else {
        println!("\nYour API is ready: cd {name} && {}", language.start);
    }

    SUCCESS
}

/// The folder name and the language, or the error message and exit code.
fn read(args: &[String]) -> Result<(&str, &'static Language), (String, u8)> {
    let name = args
        .iter()
        .find(|arg| !arg.starts_with('-'))
        .ok_or(("Give a folder name: orbel new my-api".to_owned(), USAGE))?;

    if !is_valid_name(name) {
        let message = "Use letters, digits, '.', '_' or '-' for the folder name: orbel new my-api";

        return Err((message.to_owned(), USAGE));
    }

    if Path::new(name).exists() {
        return Err((format!("The folder {name} already exists"), FAILURE));
    }

    let lang = option(args, "lang").unwrap_or("php");
    let language = language::named(lang).ok_or_else(|| {
        (
            format!("Unknown language {lang}: use one of {}", language::names()),
            USAGE,
        )
    })?;

    Ok((name, language))
}

/// The value of `--name=value`.
fn option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .find_map(|arg| arg.strip_prefix("--")?.strip_prefix(name)?.strip_prefix('='))
}

fn create(parts: &[&str], name: &str) -> bool {
    language::command(parts, "{name}", name).is_some_and(|mut command| ends_well(&mut command))
}

/// Leaves out what a clone brings and a project does not have, writes `.env` from `.env.example` when the project has
/// none, then runs the setup of the language.
fn prepare(folder: &Path, language: &Language) -> Result<(), String> {
    if language.cloned {
        remove(folder, ".git")?;
        remove(folder, "examples")?;
    }

    let (example, env) = (folder.join(".env.example"), folder.join(".env"));

    if example.is_file() && !env.exists() {
        fs::copy(example, env).map_err(|error| format!(".env could not be written: {error}"))?;
    }

    set_up(folder, language)
}

/// Removes a folder of the skeleton, if it has it.
fn remove(folder: &Path, name: &str) -> Result<(), String> {
    match fs::remove_dir_all(folder.join(name)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(format!("its {name} folder stays: {error}")),
        _ => Ok(()),
    }
}

fn set_up(folder: &Path, language: &Language) -> Result<(), String> {
    let failed = language.setup.iter().find(|command| {
        command
            .split_first()
            .is_some_and(|(program, args)| !succeeds(program, args, folder))
    });

    failed.map_or(Ok(()), |command| {
        Err(format!(
            "{} failed: read its message above, then run it in the project",
            command.join(" ")
        ))
    })
}

fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-'))
}

fn start_git(folder: &Path) -> bool {
    succeeds("git", &["init", "--quiet"], folder)
        && succeeds("git", &["add", "--all"], folder)
        && succeeds(
            "git",
            &["commit", "--quiet", "--message", "chore: create the project"],
            folder,
        )
}

fn succeeds(program: &str, args: &[&str], folder: &Path) -> bool {
    ends_well(Command::new(program).args(args).current_dir(folder))
}

/// Runs a step of the creation. What it prints is not the result of `orbel new`: it goes to the standard error.
fn ends_well(step: &mut Command) -> bool {
    step.stdout(io::stderr()).status().is_ok_and(|status| status.success())
}

#[cfg(test)]
mod tests {
    use super::is_valid_name;

    #[test]
    fn accepts_simple_folder_names() {
        assert!(is_valid_name("my-api"));
        assert!(is_valid_name("shop_v2.api"));
    }

    #[test]
    fn rejects_paths_and_hidden_folders() {
        assert!(!is_valid_name("../api"));
        assert!(!is_valid_name("my api"));
        assert!(!is_valid_name(".api"));
        assert!(!is_valid_name(""));
    }
}
