//! The `orbel` command.

mod ai;
mod check;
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
orbel check      Check that each layer uses only what it can.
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
            // With a closed terminal, only the exit code is left.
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
        "start" => only("start", rest).and_then(|()| start::start(&Project::find()?)),
        "ai" => only("ai", rest).and_then(|()| say(&ai::ai(&Project::find()?)?)),
        "check" => only("check", rest).and_then(|()| say(&check::check(&Project::find()?)?)),
        "self-update" => only("self-update", rest).and_then(|()| say(&update::update()?)),
        "test" => Err(program::hand_over(program::tests(&Project::find()?, rest))),
        // A package may add a word, so the program judges the unknown ones.
        _ => Err(program::hand_over(program::asked(
            &Project::find()?,
            words,
        )?)),
    }
}

fn only(word: &str, rest: &[OsString]) -> Result<(), Failure> {
    if rest.is_empty() {
        return Ok(());
    }

    Err(Failure::Misused(format!("Write only: orbel {word}")))
}

fn say(text: &str) -> Result<(), Failure> {
    io::stdout()
        .write_all(text.as_bytes())
        .map_err(Failure::during("Cannot write the answer"))
}
