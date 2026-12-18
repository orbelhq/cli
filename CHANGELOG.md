# Changelog

All notable changes to the Orbel CLI are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org).

## [Unreleased]

### Added

- `orbel self-update` replaces the binary with the latest release.
- `orbel new --lang=php`: every language is one entry in a table, so Go and Rust join without other changes.
- `LANGUAGES.md`: the contract a language follows to join the CLI, and the planned Go and Rust entries.
- `orbel new <name>` creates a project from `orbel/php` with Composer; `--git` starts a Git repository.
- Inside a project, every other command runs the project's `./orbel`, from any subfolder.
- `orbel list` and `orbel --version`, with `--json`; exit codes `0`, `1` and `2`.
- Static binaries for Linux, macOS and Windows attached to each release, and the `install.sh` script.
