//! `orbel new <name> [--lang=php|go|node|rust|kotlin] [--example=flat|layered] [--db=sqlite|postgres|mysql]`: creates a
//! project from the skeleton of its language.

use std::fs;
use std::io;
use std::path::Path;
use std::process::Command;

use crate::database::{Database, SQLITE};
use crate::language::{self, Language};
use crate::output::{quote, Output};
use crate::runtime::Runtime;
use crate::{skeleton, FAILURE, SUCCESS, USAGE};

/// The examples that every skeleton holds: a domain in each form.
const EXAMPLES: [&str; 2] = ["flat", "layered"];

/// The clone of the skeleton, in a project that its package manager created without the examples.
const CLONE: &str = ".orbel-skeleton";

/// What the user asks for.
struct Request<'a> {
    name: &'a str,
    language: &'static Language,
    example: Option<&'static str>,
    /// `None` for `SQLite`.
    database: Option<&'static Database>,
}

pub fn run(args: &[String], output: &Output) -> u8 {
    let request = match read(args) {
        Ok(request) => request,
        Err((message, code)) => return output.error(&message, code),
    };
    let folder = Path::new(request.name);

    if let Err(program) = create(&request) {
        let message = format!("{program} could not create the project: read its message above");

        return output.error(&message, FAILURE);
    }

    if let Err(error) = prepare(folder, &request) {
        return output.error(&format!("The project is created, but {error}"), FAILURE);
    }

    if args.iter().any(|arg| arg == "--git") && !start_git(folder) {
        return output.error(
            "The project is ready, but Git could not create its first commit",
            FAILURE,
        );
    }

    created(&request, output)
}

fn created(request: &Request, output: &Output) -> u8 {
    let Request { name, language, .. } = request;

    if output.json {
        println!(
            "{{\"created\":{},\"language\":{},\"start\":{}}}",
            quote(name),
            quote(language.name),
            quote(language.start)
        );
    } else {
        println!("\nYour API is ready: cd {name} && {}", language.start);

        if request.database.is_some_and(|database| database.url.is_some()) {
            println!("Before that, write the address of your database in .env, as DATABASE_URL.");
        }
    }

    SUCCESS
}

/// What the user asks for, or the error message and exit code.
fn read(args: &[String]) -> Result<Request<'_>, (String, u8)> {
    let name = args
        .iter()
        .find(|arg| !arg.starts_with('-'))
        .ok_or(("Give a folder name: orbel new my-api".to_owned(), USAGE))?;

    if !is_valid_name(name) {
        let message = "Use letters, digits, '.', '_' or '-' for the folder name: orbel new my-api";

        return Err((message.to_owned(), USAGE));
    }

    let lang = option(args, "lang").unwrap_or("php");
    let language = language::named(lang).ok_or_else(|| unknown("language", lang, &language::names()))?;
    let request = Request {
        name,
        language,
        example: option(args, "example").map(example).transpose()?,
        database: database(language, option(args, "db").unwrap_or(SQLITE))?,
    };

    if Path::new(name).exists() {
        return Err((format!("The folder {name} already exists"), FAILURE));
    }

    if let Some(message) = language.runtime.and_then(Runtime::too_old) {
        return Err((message, FAILURE));
    }

    Ok(request)
}

/// The value of `--name=value`.
fn option<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .find_map(|arg| arg.strip_prefix("--")?.strip_prefix(name)?.strip_prefix('='))
}

fn example(name: &str) -> Result<&'static str, (String, u8)> {
    EXAMPLES
        .into_iter()
        .find(|example| *example == name)
        .ok_or_else(|| unknown("example", name, &EXAMPLES.join(", ")))
}

fn database(language: &Language, name: &str) -> Result<Option<&'static Database>, (String, u8)> {
    let database = language.databases.iter().find(|database| database.name == name);

    if database.is_none() && name != SQLITE {
        let servers: Vec<_> = language.databases.iter().map(|database| database.name).collect();

        return Err(unknown("database", name, &format!("{SQLITE}, {}", servers.join(", "))));
    }

    Ok(database)
}

fn unknown(kind: &str, value: &str, known: &str) -> (String, u8) {
    (format!("Unknown {kind} {value}: use one of {known}"), USAGE)
}

/// Creates the project from the skeleton of its language, or gives the name of the program that failed.
fn create(request: &Request) -> Result<(), &'static str> {
    let Some(parts) = request.language.create else {
        return if clone(request.language, Path::new(request.name)) {
            Ok(())
        } else {
            Err("git")
        };
    };
    let created = language::command(parts, "{name}", request.name).is_some_and(|mut command| ends_well(&mut command));

    if created {
        Ok(())
    } else {
        Err(parts[0])
    }
}

fn clone(language: &Language, folder: &Path) -> bool {
    let mut command = Command::new("git");
    command.args(["clone", "--quiet", "--depth", "1", language.skeleton]);

    ends_well(command.arg(folder))
}

/// Leaves in the project only what it needs, with the example and the database of the request, then writes `.env` from
/// `.env.example` when it has none, and runs the setup.
fn prepare(folder: &Path, request: &Request) -> Result<(), String> {
    if request.language.create.is_none() {
        skeleton::remove(&folder.join(".git"))?;
    }

    if let Some(example) = request.example {
        lay_example(folder, request.language, example)?;
    }

    skeleton::clean(folder)?;

    if let Some(database) = request.database {
        skeleton::set_database(folder, database)?;
    }

    let (example, env) = (folder.join(".env.example"), folder.join(".env"));

    if example.is_file() && !env.exists() {
        fs::copy(example, env).map_err(|error| format!(".env could not be written: {error}"))?;
    }

    set_up(folder, request)
}

/// Lays an example over the project. A project that is not a clone does not hold them: they come from the repository.
fn lay_example(folder: &Path, language: &Language, example: &str) -> Result<(), String> {
    if language.create.is_none() {
        return skeleton::lay(&folder.join("examples").join(example), folder);
    }

    let source = folder.join(CLONE);

    if !clone(language, &source) {
        return Err(format!("git could not clone {} for its examples", language.skeleton));
    }

    let laid = skeleton::lay(&source.join("examples").join(example), folder);

    skeleton::remove(&source).and(laid)
}

/// Runs the setup of the language, then those of the example and of the database.
fn set_up(folder: &Path, request: &Request) -> Result<(), String> {
    let language = request.language;
    let example = request.example.filter(|example| *example == "layered");
    let steps = [
        language.setup,
        example.map_or(&[], |_| language.layered_setup),
        request.database.map_or(&[], |database| database.setup),
    ];
    let failed = steps.into_iter().flatten().find(|command| {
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
