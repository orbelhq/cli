<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/art/orbel-logotype-reverse.svg">
    <img src=".github/art/orbel-logotype.svg" alt="Orbel" width="260">
  </picture>
</p>

<p align="center"><strong>Production APIs, domain by domain.</strong></p>

<p align="center">
  <a href="https://github.com/orbelhq/cli/actions/workflows/ci.yml"><img src="https://github.com/orbelhq/cli/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/orbelhq/cli/releases"><img src="https://img.shields.io/github/v/release/orbelhq/cli" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License"></a>
</p>

## About the Orbel CLI

`orbel` is the command you install once on your computer. It creates [Orbel](https://orbelhq.com)
projects, in PHP, Go, Node.js, Rust or Kotlin, and, inside a project, runs the project's own commands. It is a single static binary
for Linux, macOS and Windows.

## Installation

With Homebrew, on macOS and Linux:

```bash
brew install orbelhq/tap/orbel
```

With the installation script, on Linux and macOS:

```bash
curl -fsSL https://raw.githubusercontent.com/orbelhq/cli/0.x/install.sh | sh
```

The script puts `orbel` in `~/.orbel/bin` (set `ORBEL_INSTALL_DIR` to change it). On Windows, download
`orbel-windows-x86_64.exe` from the [latest release](https://github.com/orbelhq/cli/releases/latest) and save
it as `orbel.exe` in a folder of your `PATH`.

With Rust installed, you can also build it: `cargo install --git https://github.com/orbelhq/cli`.

## Usage

```bash
orbel new my-api        # create a PHP project, with PHP 8.4+ and Composer
cd my-api
orbel up                # start it
orbel check             # style, static analysis and tests
```

In Go, with Go 1.26+ and Git:

```bash
orbel new my-api --lang=go
cd my-api
orbel serve             # start it on http://localhost:8000
orbel check             # gofmt, go vet, golangci-lint and tests
```

In TypeScript, with Node.js 26+ and Git:

```bash
orbel new my-api --lang=node
cd my-api
orbel serve             # start it on http://localhost:8000
orbel check             # Prettier, TypeScript, ESLint and tests
```

In Rust, with the toolchain of [rustup](https://rustup.rs) and Git:

```bash
orbel new my-api --lang=rust
cd my-api
orbel serve             # compile it and start it on http://localhost:8000
orbel check             # format, strict rules, Clippy and tests
```

In Kotlin, with a JDK 21 and Git (on Windows, from Git Bash):

```bash
orbel new my-api --lang=kotlin
cd my-api
orbel serve             # compile it and start it on http://localhost:8000
orbel check             # ktlint, detekt, strict rules and tests
```

A new project is empty. To start from an example, a domain with its migrations and its tests, or on another database than
SQLite:

```bash
orbel new my-api --example=flat                          # the users, a file per role
orbel new my-api --example=layered --db=postgres         # the orders, in layers, on PostgreSQL
```

With `--db=postgres` or `--db=mysql`, a PHP project gets its server in `compose.yaml` from
[Capsule](https://github.com/orbelhq/capsule). In the other languages, write the address of yours in `.env`, as `DATABASE_URL`.
For now, tests of the skeletons in Node.js, Rust and Kotlin run on SQLite whatever the database is: there, `orbel check` fails
on a migration written for a server, such as that of the example `flat`.

| Command | What it does |
| --- | --- |
| `orbel new <name>` | Creates the project in the folder `<name>`. `--lang` picks its language (`php`, the default, from `orbel/php`, `go`, from `orbelhq/go`, `node`, from `orbelhq/node`, `rust`, from `orbelhq/rust`, or `kotlin`, from `orbelhq/kotlin`); `--example=flat` or `--example=layered` starts from an example, which PHP takes with Git from the latest state of `orbelhq/php`; `--db` picks its database (`sqlite`, the default, `postgres` or `mysql`); `--git` starts a Git repository with a first commit. What Composer, Git or npm prints goes to the standard error. |
| `orbel list` | Lists the commands. Inside a project, it lists the project's commands. |
| `orbel --version` | Prints the version of the CLI. |
| `orbel self-update` | Replaces `orbel` with its latest release. |
| Any other command | Inside a project, runs the project's `./orbel` with the same arguments: `check`, `routes`, `up`... |

A project is the closest folder, from the current one up, that holds the CLI of its language: the `orbel` script in
PHP, `cmd/orbel/main.go` in Go, `src/orbel.ts` in Node.js, `src/bin/orbel.rs` in Rust, `src/main/kotlin/Main.kt` in Kotlin. The project's
commands come from the Orbel version installed in the project, so each project runs the commands of its own version. The next languages join the same way:
see [LANGUAGES.md](LANGUAGES.md).

`orbel new`, `orbel list`, `orbel --version`, `orbel self-update` and the project's commands accept `--json` for one JSON
object on the standard output. The exit code is `0` on success, `1` on failure and `2` for a wrong command line.

## Development

You need Rust (stable). `cargo run -- list` runs the CLI, and `cargo xtask check` is the only verification command. The
map of the code is in [AGENTS.md](AGENTS.md#layout).

Publishing a release builds the binaries, attaches them to it and updates the formula in
[orbelhq/homebrew-tap](https://github.com/orbelhq/homebrew-tap).

## Contributing

Thank you for considering contributing to Orbel! Read the [contribution guide](CONTRIBUTING.md). Questions, bugs and
ideas go to the [issues of php-framework](https://github.com/orbelhq/php-framework/issues), whatever the tool.

## Code of Conduct

To keep the Orbel community welcoming to all, please read and respect the
[Code of Conduct](https://github.com/orbelhq/.github/blob/main/CODE_OF_CONDUCT.md).

## Security Vulnerabilities

Please do not open a public issue for a security problem: follow the
[security policy](https://github.com/orbelhq/php-framework/security/policy).

## License

Orbel is open source software licensed under the [MIT license](LICENSE).
