# Languages

Orbel exists in several languages: PHP, Go, Node.js, Rust and Kotlin today, then others. The global `orbel` command
works the same way for all of them: it creates a project, then hands every other command to the CLI that the
project ships. Running a project (`orbel up`, `orbel serve`), checking it (`orbel check`) or listing its
routes (`orbel routes`) is therefore the job of each language's own CLI, at the framework version installed
in the project.

## The contract

A language joins the global CLI when it provides these four things.

| Piece | Rule |
| --- | --- |
| Core | Repository `orbelhq/<language>-framework`, published with the language's package manager. |
| Skeleton | Repository `orbelhq/<language>`: the starting point of a project, which depends on the core. It has the tree of the [reference schema](https://github.com/orbelhq/.github/blob/main/docs/architecture/REFERENCE-SCHEMA.md): no domain, a `Dockerfile` at its root, and its examples in `examples/flat` and `examples/layered`, which a new project gets only with `--example`. |
| Project CLI | Shipped by the skeleton at a fixed path, its marker. It implements the commands below. |
| Entry | One `Language` in `LANGUAGES` (`src/language.rs`), with its servers in `src/database.rs` and a test in `tests/`. |

Every project CLI implements the same commands, with the same options and output:

| Command | Role |
| --- | --- |
| `list` | Lists the commands; `--json` gives `{"version": ..., "commands": [...]}` |
| `check` | Style, static analysis and tests in one pass |
| `routes` | Lists the routes by version |
| `up` | Starts the project with Docker |
| `serve` | Starts the project without Docker, reloading on each change |

Each command accepts `--json` for one JSON object on the standard output, and exits with `0` on success,
`1` on failure and `2` for a wrong command line.

## Entries

| `--lang` | Marker | Create | Run the project CLI | State |
| --- | --- | --- | --- | --- |
| `php` | `orbel` | `composer create-project orbel/php <name>` | `php <root>/orbel` | Available |
| `go` | `cmd/orbel/main.go` | `git clone --depth 1 https://github.com/orbelhq/go <name>`, then cleaned | `go -C <root> run ./cmd/orbel` | Available |
| `node` | `src/orbel.ts` | `git clone --depth 1 https://github.com/orbelhq/node <name>`, then cleaned, `git init` and `npm install` | `node --env-file-if-exists=.env src/orbel.ts`, in `<root>` | Available |
| `rust` | `src/bin/orbel.rs` | `git clone --depth 1 https://github.com/orbelhq/rust <name>`, then cleaned | `cargo run --quiet --manifest-path <root>/Cargo.toml --bin orbel --` | Available |
| `kotlin` | `src/main/kotlin/Main.kt` | `git clone --depth 1 https://github.com/orbelhq/kotlin <name>`, then cleaned | `sh <root>/orbel` | Available |

A folder takes the language of the first entry of `LANGUAGES` whose marker it holds. Kotlin comes before PHP there, as
its projects also have a file `orbel` at their root.

"Cleaned" leaves out what serves only the repository of the skeleton: `.git`, `examples`, `scripts/examples.sh`,
`.github/workflows/parity.yml` and, in `AGENTS.md`, the section `## Parity`, the step "Check the parity" of `## Before you
hand back` and the command of the examples. A PHP project is cleaned too.

`--example=<name>` copies `examples/<name>` over the project. `--db=postgres` and `--db=mysql` do what the section "The
Database" of the skeleton's `README.md` says: they replace `DATABASE_URL=sqlite:storage/database.sqlite` in `.env.example`
and the driver of SQLite in the code. A skeleton that moves one of these texts changes `src/database.rs` too: `orbel new`
fails when it does not find them.

`orbel new` refuses a PHP older than the skeleton accepts, as Composer would take an old version of the skeleton.
A PHP skeleton that needs a newer PHP changes `src/runtime.rs` too.

An entry goes into `LANGUAGES` in the same release as its skeleton, never before: `orbel new --lang=<name>`
must always create a project that works. Creating a project needs only the language's own tools and Git.
The project CLI receives the user's arguments unchanged. After creating a project, `orbel new` writes `.env`
from `.env.example` when the skeleton ships one and the project has no `.env` yet.
