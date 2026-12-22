<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset=".github/art/orbel-logotype-reverse.svg">
    <img src=".github/art/orbel-logotype.svg" alt="Orbel" width="260">
  </picture>
</p>

<p align="center"><strong>Ship APIs at the speed of thought.</strong></p>

<p align="center">
  <a href="https://github.com/orbelhq/cli/actions/workflows/ci.yml"><img src="https://github.com/orbelhq/cli/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="License"></a>
</p>

## About

`orbel` is the command you install once on your computer. It creates [Orbel](https://orbelhq.com)
projects, in PHP, Go or Node.js, and, inside a project, runs the project's own commands. It is a single static binary for
Linux, macOS and Windows.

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

In TypeScript, with Node.js 26+, Bun 1.5+ and Git:

```bash
orbel new my-api --lang=node
cd my-api
orbel serve             # start it on http://localhost:8000
orbel check             # Prettier, TypeScript, ESLint and tests
```

| Command | What it does |
| --- | --- |
| `orbel new <name>` | Creates the project in the folder `<name>`. `--lang` picks its language (`php`, the default, from `orbel/php`, `go`, from `orbelhq/go`, or `node`, from `orbelhq/node`); `--git` starts a Git repository with a first commit. |
| `orbel list` | Lists the commands. Inside a project, it lists the project's commands. |
| `orbel --version` | Prints the version of the CLI. |
| `orbel self-update` | Replaces `orbel` with its latest release. |
| Any other command | Inside a project, runs the project's `./orbel` with the same arguments: `check`, `routes`, `up`... |

A project is the closest folder, from the current one up, that holds the CLI of its language: the `orbel`
script in PHP, `cmd/orbel/main.go` in Go, `src/orbel.ts` in Node.js. The project's commands come from the Orbel version installed in the project, so each project
runs the commands of its own version. Rust and the next languages join the same way: see
[LANGUAGES.md](LANGUAGES.md).

`orbel list`, `orbel --version`, `orbel self-update` and the project's commands accept `--json` for one JSON object on the
standard output. The exit code is `0` on success, `1` on failure and `2` for a wrong command line.

## Development

You need Rust (stable).

```bash
cargo run -- list        # run the CLI
cargo xtask check        # the only verification command
```

| Path | Content |
| --- | --- |
| `src/main.rs` | Reads the command line and runs the command. |
| `src/language.rs` | The supported languages: how to create a project, find it and run its CLI. |
| `src/new.rs` | `orbel new`. |
| `src/update.rs` | `orbel self-update`. |
| `src/project.rs` | Finds the project and runs its CLI. |
| `src/output.rs` | Text and JSON output. |
| `tests/cli.rs` | Runs the binary in temporary folders. |
| `install.sh` | The installation script. |
| `scripts/homebrew-formula.sh` | Writes the Homebrew formula of a release. |

Publishing a release builds the binaries, attaches them to it and updates the formula in
[orbelhq/homebrew-tap](https://github.com/orbelhq/homebrew-tap).

## Contributing

Thank you for considering contributing! Read [CONTRIBUTING.md](CONTRIBUTING.md).

## Code of Conduct

Please read and respect the [Code of Conduct](https://github.com/orbelhq/.github/blob/main/CODE_OF_CONDUCT.md).

## Security Vulnerabilities

Please do not open a public issue for a security problem: follow the
[security policy](https://github.com/orbelhq/php-framework/security/policy).

## License

Open source software licensed under the [MIT license](LICENSE).
