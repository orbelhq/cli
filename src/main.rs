//! `orbel`: creates Orbel projects and, inside a project, runs the project's own `./orbel`.

mod database;
mod language;
mod new;
mod output;
mod project;
mod runtime;
mod skeleton;
mod update;

use std::env;
use std::process::ExitCode;

use output::Output;

/// The command ran and succeeded.
const SUCCESS: u8 = 0;
/// The command ran and failed.
const FAILURE: u8 = 1;
/// The command line is wrong: unknown command, missing or invalid argument.
const USAGE: u8 = 2;

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The commands of the global CLI, as name and description.
const COMMANDS: &[(&str, &str)] = &[
    (
        "new <name>",
        "Create a new Orbel API project (--lang=php, go, node, rust or kotlin, --example=flat or layered, \
         --db=sqlite, postgres or mysql, --git starts a Git repository)",
    ),
    ("list", "List the commands"),
    ("self-update", "Replace orbel with its latest release"),
];

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();

    ExitCode::from(run(&args))
}

fn run(args: &[String]) -> u8 {
    let output = Output::new(args);

    match args.first().map(String::as_str) {
        Some("new") => new::run(&args[1..], &output),
        Some("--version" | "-V") => version(&output),
        Some("self-update") => update::run(&output),
        first => match env::current_dir().ok().and_then(|cwd| project::find(&cwd)) {
            Some((root, language)) => project::forward(&root, language, args, &output),
            None => list(first, &output),
        },
    }
}

fn version(output: &Output) -> u8 {
    if output.json {
        println!("{{\"version\":{}}}", output::quote(VERSION));
    } else {
        println!("Orbel CLI {VERSION}");
    }

    SUCCESS
}

/// Lists the commands outside a project. Any command other than `list` or an option is unknown there.
fn list(first: Option<&str>, output: &Output) -> u8 {
    let unknown = first.filter(|name| *name != "list" && *name != "help" && !name.starts_with('-'));

    if let Some(name) = unknown {
        return output.error(
            &format!("Unknown command \"{name}\": run it inside an Orbel project, or create one with orbel new my-api"),
            USAGE,
        );
    }

    if output.json {
        println!("{}", output::commands_json(VERSION, COMMANDS));
    } else {
        println!("{}", output::commands_text(VERSION, COMMANDS));
    }

    SUCCESS
}
