//! The `orbel` command.

mod add;
mod ai;
mod approve;
mod check;
mod composer;
mod docker;
mod failure;
mod folder;
mod make;
mod new;
mod program;
mod project;
mod random;
mod routes;
mod self_update;
mod settings;
mod start;
mod terminal;
mod update;
mod watchdog;

use std::borrow::Cow;
use std::env;
use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

use failure::Failure;
use project::Project;

const HELP: &str = "\
orbel new        Create a project: orbel new shop --language php
                 Choose its database, and what it starts with:
                 orbel new shop --language php --database postgresql --with redis,auth
                 Add --docker to run its database, Redis or Memcached in Docker.
orbel start      Start everything on your machine, and follow each change. Ctrl+C stops it.
                 It is for your machine only: a server runs the program of the project.
orbel make       Write new code, with every file in its place: orbel make domain Invoice,
                 orbel make action CancelInvoice --domain Invoices,
                 orbel make query getInvoiceHistory --domain Invoices,
                 orbel make event InvoiceCancelled --domain Invoices,
                 orbel make rule \"A paid invoice cannot be cancelled.\" --domain Invoices
                 --code invoice_already_paid
orbel run        Run an action of your project: orbel run CreateUser email=ada@example.com
orbel routes     Show each address, and who can call it.
orbel jobs       Show the background work: what waits, what is planned, what is set aside.
orbel feature    Open or close an address that has a switch: orbel feature instant-refund on
orbel test       Run the tests.
orbel check      Format the code, then check that each layer uses only what it can, that no
                 function or file is too big, that PHPStan finds no error, that the tests pass,
                 that no package has a known vulnerability, and that nothing breaks the version
                 that you approved. In a CI, it changes no file.
orbel approve    Check everything, show which addresses open, close or change, then write what
                 you approve in approved.json.
orbel backup     Copy the database, even while it is used.
orbel restore    Bring a copy back, where there is no database yet.
orbel add        Turn on a part of Orbel: orbel add auth, jwt, mcp, jobs,
                 feature-flags, files, webhooks, push, api-keys, idempotency or cache
orbel docker     Run your database, Redis or Memcached in Docker: orbel docker init --with redis
orbel update     Update Orbel in this project, and write the migrations and the files for AI
                 tools that it needs.
orbel ai sync    Write the files for AI tools, repair them, or bring them up to date.

orbel self-update    Bring this command itself up to date.
";

fn main() -> ExitCode {
    let arguments: Vec<OsString> = env::args_os().skip(1).collect();

    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(failure) => {
            // With a closed terminal, only the exit code is left.
            writeln!(io::stderr(), "{failure}").map_or(ExitCode::FAILURE, |()| failure.code())
        }
    }
}

fn run(arguments: &[OsString]) -> Result<(), Failure> {
    let (command, rest) = split_command(arguments);

    if let Some(answer) = answer_named(&command) {
        refuse_arguments(&command, rest)?;

        return print(&answer()?);
    }

    if let Some(change) = change_named(&command) {
        return change(&Project::find()?, rest);
    }

    match command.as_ref() {
        "" | "--help" | "-h" => print(HELP),
        "--version" | "-V" => print(concat!("orbel ", env!("CARGO_PKG_VERSION"), "\n")),
        "start" => refuse_arguments("start", rest).and_then(|()| start::start(&Project::find()?)),
        "new" => print(&new::create(rest)?),
        "ai" => write_ai_files(rest),
        "test" => Err(program::replace_process(program::phpunit(
            &Project::find()?,
            rest,
        ))),
        // A package may add a command, so the kernel judges the unknown ones.
        _ => Err(program::replace_process(program::kernel_command(
            &Project::find()?,
            arguments,
        )?)),
    }
}

fn split_command(arguments: &[OsString]) -> (Cow<'_, str>, &[OsString]) {
    arguments
        .split_first()
        .map_or((Cow::Borrowed(""), arguments), |(command, rest)| {
            (command.to_string_lossy(), rest)
        })
}

type Answer = fn() -> Result<String, Failure>;

/// A command that is complete in one word.
fn answer_named(command: &str) -> Option<Answer> {
    match command {
        "routes" => Some(|| routes::show(&Project::find()?)),
        "self-update" => Some(self_update::update),
        "update" => Some(update::update),
        _ => None,
    }
}

type Change = fn(&Project, &[OsString]) -> Result<(), Failure>;

/// A command that can write in the project.
fn change_named(command: &str) -> Option<Change> {
    match command {
        "add" => Some(|project, rest| print(&add::add(project, rest)?)),
        "approve" => Some(approve::approve),
        "check" => Some(|project, rest| {
            refuse_arguments("check", rest)?;
            check::check(project)
        }),
        "docker" => Some(docker::run),
        "make" => Some(|project, rest| print(&make::make(project, rest)?)),
        _ => None,
    }
}

fn write_ai_files(rest: &[OsString]) -> Result<(), Failure> {
    if rest != ["sync"] {
        return Err(Failure::WrongUsage("Write: orbel ai sync".to_owned()));
    }

    print(&ai::sync(&Project::find()?)?)
}

fn refuse_arguments(command: &str, rest: &[OsString]) -> Result<(), Failure> {
    if rest.is_empty() {
        return Ok(());
    }

    Err(Failure::WrongUsage(format!("Write only: orbel {command}")))
}

fn print(text: &str) -> Result<(), Failure> {
    io::stdout()
        .write_all(text.as_bytes())
        .map_err(Failure::during("Cannot write the answer"))
}
