//! The `orbel` command: works with the Orbel project of the current folder.

mod ai;
mod failure;
mod file;
mod program;
mod project;
mod release;
mod settings;
mod start;
mod update;
mod version;

use std::env;
use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::process::ExitCode;

use failure::Failure;
use project::Project;

const HELP: &str = "\
orbel start      Start everything on your machine, and follow each change. Ctrl+C stops it.
orbel user       Create an account: orbel user ada@example.com team
orbel routes     Show each address, and who can call it.
orbel jobs       Show the background work: what waits, what is planned, what is set aside.
orbel feature    Open or close an address that has a switch: orbel feature instant-refund on
orbel test       Run the tests.
orbel backup     Copy a SQLite database, even while it is used.
orbel restore    Bring a copy back, where there is no database yet.
orbel ai         Write the files for AI tools, repair them, or bring them up to date.

orbel self-update    Bring this command itself up to date.
";

fn main() -> ExitCode {
    let words: Vec<OsString> = env::args_os().skip(1).collect();

    match run(&words) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            // Nothing is left to try when the terminal itself is closed: the exit code says it.
            writeln!(io::stderr(), "{failure}").map_or(ExitCode::FAILURE, |()| failure.code())
        }
    }
}

fn run(words: &[OsString]) -> Result<(), Failure> {
    let (word, rest) = words
        .split_first()
        .map_or((OsStr::new(""), words), |(word, rest)| (word, rest));

    match word.to_string_lossy().as_ref() {
        "" | "--help" | "-h" => say(HELP),
        "--version" | "-V" => say(concat!("orbel ", env!("CARGO_PKG_VERSION"), "\n")),
        "start" if rest.is_empty() => start::start(&Project::find()?),
        "start" => Err(Failure::Misused("Write only: orbel start".to_owned())),
        "ai" if rest.is_empty() => say(&ai::ai(&Project::find()?)?),
        "ai" => Err(Failure::Misused("Write only: orbel ai".to_owned())),
        "self-update" if rest.is_empty() => say(&update::update()?),
        "self-update" => Err(Failure::Misused("Write only: orbel self-update".to_owned())),
        "test" => Err(program::hand_over(program::tests(&Project::find()?, rest))),
        // A package may add a word, so the program judges the ones that are unknown here.
        _ => Err(program::hand_over(program::asked(
            &Project::find()?,
            words,
        )?)),
    }
}

fn say(text: &str) -> Result<(), Failure> {
    io::stdout()
        .write_all(text.as_bytes())
        .map_err(Failure::during("Cannot write the answer"))
}
