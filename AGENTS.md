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
| `src/language.rs` | `LANGUAGES`: per language, the `--lang` name, the project marker file, the create, setup and run commands |
| `src/new.rs` | `orbel new <name> [--lang=php|go|node|rust|kotlin]`: runs the language's create command, removes a cloned skeleton's history and examples, writes `.env`, runs its setup, then Git with `--git` |
| `src/update.rs` | `orbel self-update`: downloads the latest release asset with `curl` and swaps the binary |
| `src/project.rs` | Finds the project (closest folder with a language marker) and runs its CLI with the user's arguments, in the place of `orbel` on Unix |
| `src/output.rs` | Text output, or one JSON object with `--json` |
| `tests/cli.rs` | Runs the binary in temporary folders, with fake `php`, `composer`, `go`, `node`, `npm`, `cargo`, `sh`, `git` and `curl` on Unix |

## Rules

- The global CLI only creates projects and forwards commands. Every project command lives in the
  framework, so it follows the project's version.
- A new language (Go, Rust...) is one entry in `LANGUAGES`, added in the release of its skeleton and following
  the contract in `LANGUAGES.md`; nothing else in the CLI depends on a language.
- Same commands, options and output as the project CLI: `--json` everywhere, exit codes `0` success,
  `1` failure, `2` wrong command line.
- clippy pedantic with `-D warnings`; no `unwrap`, `expect` or `panic` outside tests; no `unsafe`.
- Functions ≤ 30 lines, files ≤ 300 lines, ≤ 4 parameters, nesting ≤ 3, lines ≤ 120 characters.
- Every behaviour change has a test in `tests/cli.rs`.
- Keep it small: no feature, option or dependency that nobody uses yet.
- Code, comments and messages in English. Commits follow Conventional Commits.
- A pull request holds exactly one commit; it targets the default branch `0.x`.
