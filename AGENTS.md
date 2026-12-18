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
| `src/new.rs` | `orbel new <name>`: `composer create-project orbel/php`, then Git with `--git` |
| `src/project.rs` | Finds the project (closest folder with an `orbel` file) and runs `php <root>/orbel <args>` |
| `src/output.rs` | Text output, or one JSON object with `--json` |
| `tests/cli.rs` | Runs the binary in temporary folders, with fake `php` and `composer` on Unix |

## Rules

- The global CLI only creates projects and forwards commands. Every project command lives in the
  framework, so it follows the project's version.
- Same commands, options and output as the project CLI: `--json` everywhere, exit codes `0` success,
  `1` failure, `2` wrong command line.
- clippy pedantic with `-D warnings`; no `unwrap`, `expect` or `panic` outside tests; no `unsafe`.
- Functions ≤ 30 lines, files ≤ 300 lines, ≤ 4 parameters, nesting ≤ 3, lines ≤ 120 characters.
- Every behaviour change has a test in `tests/cli.rs`.
- Keep it small: no feature, option or dependency that nobody uses yet.
- Code, comments and messages in English. Commits follow Conventional Commits.
- A pull request holds exactly one commit; it targets the default branch `0.x`.
