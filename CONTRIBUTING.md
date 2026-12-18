# Contributing to the Orbel CLI

Thank you for helping. Work on your own fork, one branch per change, from the default branch `0.x`.

```bash
git clone https://github.com/<you>/cli.git && cd cli
git switch -c fix/project-lookup
cargo xtask check   # must pass
git commit -s -m "fix: find the project from a subfolder"
```

## Where a change goes

The file map is in [AGENTS.md](AGENTS.md#layout). Most changes land in one of these places:

| Change | Where | Test |
| --- | --- | --- |
| A command of Orbel projects (`up`, `check`, `routes`...) | Not here: in the framework, for example [orbelhq/php-framework](https://github.com/orbelhq/php-framework) | — |
| A global command, run outside any project | A module in `src/`, one arm of the `match` in `run()` and one line in `COMMANDS` (`src/main.rs`) | `tests/cli.rs` |
| A language | One entry in `LANGUAGES` (`src/language.rs`), once its skeleton is published | `tests/cli.rs` |
| The text or JSON output | `src/output.rs` | `tests/cli.rs` |
| The installation | `install.sh`, and the matching section of the README | Run it in a container |

## Definition of done

- `cargo xtask check` passes: rustfmt, clippy pedantic, tests.
- Every behaviour change comes with a test in `tests/cli.rs`.
- No `unwrap`, `expect` or `panic` outside tests, no `unsafe`.

## Commits

A pull request holds exactly one commit, following Conventional Commits. The `Single commit` check
enforces it, and pull requests are merged with "Squash and merge".

New features start as an issue titled `RFC: ...` in the [core repository](https://github.com/orbelhq/php-framework/issues).
