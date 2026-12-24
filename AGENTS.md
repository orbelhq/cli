# AGENTS.md — Orbel CLI

The global `orbel` command: it creates Orbel projects and, inside a project, runs the project's `./orbel`.
A single static Rust binary, with no dependency.

## Commands

- Run: `cargo run -- <command>`
- Verify: `cargo xtask check` (rustfmt, clippy, tests). A task is finished only when it passes.

## Layout

| Path | Content |
| --- | --- |
| `src/main.rs` | Reads the command line, dispatches, `list` and `--version` |
| `src/language.rs` | `LANGUAGES`: per language, the `--lang` name, the project marker file, the skeleton, the create, setup and run commands |
| `src/database.rs` | The servers of `--db`: per language, the driver, the address and the commands that a new project needs |
| `src/runtime.rs` | The oldest PHP that the skeleton accepts, which `orbel new` checks before it creates a project |
| `src/skeleton.rs` | The files of a new project: leaves out what only the skeleton uses, lays an example, sets the database |
| `src/new.rs` | `orbel new <name> [--lang=php|go|node|rust|kotlin] [--example=flat|layered] [--db=sqlite|postgres|mysql]`: creates the project, prepares its files, writes `.env`, runs the setup, then Git with `--git` |
| `src/update.rs` | `orbel self-update`: downloads the latest release asset with `curl` and swaps the binary |
| `src/project.rs` | Finds the project (closest folder with a language marker) and runs its CLI with the user's arguments, in the place of `orbel` on Unix |
| `src/output.rs` | Text output, or one JSON object with `--json` |
| `tests/new.rs`, `tests/new_php.rs`, `tests/cli.rs` | `orbel new`, its PHP projects, then every other command: run the binary in temporary folders, with fake `php`, `composer`, `go`, `git`... on Unix, of `tests/common/` |

## Rules

- The global CLI only creates projects and forwards commands. Every project command lives in the
  framework, so it follows the project's version.
- A new language (Go, Rust...) is one entry in `LANGUAGES`, with its servers in `src/database.rs`, added in the release
  of its skeleton and following the contract in `LANGUAGES.md`.
- Same commands, options and output as the project CLI: `--json` everywhere, exit codes `0` success,
  `1` failure, `2` wrong command line.
- clippy pedantic with `-D warnings`; no `unwrap`, `expect` or `panic` outside tests; no `unsafe`.
- Functions ≤ 30 lines, files ≤ 300 lines, ≤ 4 parameters, nesting ≤ 3, lines ≤ 120 characters.
- Every behaviour change has a test in `tests/`.
- Keep it small: no feature, option or dependency that nobody uses yet.
- Code, comments and messages in English. Commits follow Conventional Commits.
- A pull request holds exactly one commit; it targets the default branch `0.x`.
