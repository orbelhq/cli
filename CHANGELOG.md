# Changelog

All notable changes to the Orbel CLI are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org).

## [Unreleased]

## [0.5.1] - 2026-12-24

### Changed

- `orbel new` stops with a clear message when PHP is older than 8.4, and creates nothing. Composer used to create the
  project from an old version of the skeleton, with one line about it among its own messages.

## [0.5.0] - 2026-12-24

### Added

- `orbel new --example=flat` or `--example=layered` starts the project with an example of the skeleton, a domain with its
  migrations and its tests, in place of an empty one. In PHP, it is cloned from `orbelhq/php`, with Git.
- `orbel new --db=postgres` or `--db=mysql` sets the project for this database: its driver, `DATABASE_URL` in `.env.example`
  and `.env`, and the migrations of the example in its SQL. In PHP, Capsule adds the server to `compose.yaml`.

### Changed

- A new project no longer gets what serves only the repository of its skeleton: `scripts/examples.sh`,
  `.github/workflows/parity.yml` and, in `AGENTS.md`, the section "Parity", its step in "Before you hand back" and the
  command of the examples.

## [0.4.0] - 2026-12-24

### Added

- Kotlin: `orbel new my-api --lang=kotlin` clones `orbelhq/kotlin` without its history or its examples. Inside a Kotlin
  project, every other command runs its script `orbel` with `sh`, which Git Bash has on Windows.

## [0.3.0] - 2026-12-23

### Added

- Node.js: `orbel new my-api --lang=node` clones `orbelhq/node` without its history, starts a Git repository and runs
  `npm install`. Inside a Node.js project, every other command runs `src/orbel.ts` with Node.js, at the root of the project.
- Rust: `orbel new my-api --lang=rust` clones `orbelhq/rust` without its history. Inside a Rust project, every other
  command runs the `orbel` of its packages with Cargo.
- `orbel new --json` prints one object, `{"created":"my-api","language":"php","start":"orbel up"}`. What the steps of
  the creation print goes to the standard error, with or without `--json`.

### Changed

- A project cloned from its skeleton, in Go, Node.js or Rust, does not get the folder `examples/`: the skeletons of Orbel
  are empty, and keep their example domains there. In PHP, Composer already leaves it out.

### Fixed

- Ctrl-C in `orbel up` or `orbel serve` gave the terminal back before the project had stopped: on Linux and macOS, the
  command of the project takes the place of `orbel`.
- `orbel new -h` no longer creates a folder `-h`: a name never starts with `-`.

## [0.2.0] - 2026-12-20

### Added

- Homebrew: `brew install orbelhq/tap/orbel`; each release updates the formula in `orbelhq/homebrew-tap`.
- Go: `orbel new my-api --lang=go` clones `orbelhq/go` without its history, and inside a Go project every other
  command runs `go run ./cmd/orbel` (`orbel serve`, `orbel check`, `orbel routes`).
- `orbel new` writes `.env` from `.env.example` when the project has none.

## [0.1.0] - 2026-12-18

### Added

- `orbel new <name>` creates a project from `orbel/php` with Composer; `--lang=php` picks the language and
  `--git` starts a Git repository.
- Inside a project, every other command runs the project's own CLI, from any subfolder.
- `orbel list`, `orbel --version` and `orbel self-update`, with `--json`; exit codes `0`, `1` and `2`.
- One table for the languages of Orbel projects, and `LANGUAGES.md`: the contract a language follows to join
  the CLI, with the planned Go and Rust entries.
- Static binaries for Linux, macOS and Windows attached to each release, and the `install.sh` script.

[Unreleased]: https://github.com/orbelhq/cli/compare/v0.5.1...HEAD
[0.5.1]: https://github.com/orbelhq/cli/compare/v0.5.0...v0.5.1
[0.5.0]: https://github.com/orbelhq/cli/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/orbelhq/cli/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/orbelhq/cli/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/orbelhq/cli/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/orbelhq/cli/releases/tag/v0.1.0
