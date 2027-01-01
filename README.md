<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/orbelhq/art/main/logo/products/orbel-cli-reverse.svg">
    <img src="https://raw.githubusercontent.com/orbelhq/art/main/logo/products/orbel-cli.svg" alt="Orbel CLI" width="290">
  </picture>
</p>

<p align="center"><strong>Easy to build. Hard to break.</strong></p>

## About the Orbel Command

`orbel` is the command that you install once on your computer to build APIs with [Orbel](https://github.com/orbelhq). It
creates your projects and works with them, in PHP, Go, Rust, Node.js and Kotlin. The words are the same in every
language, and a project holds no command of its own.

The steps to install it will be on this page from its first release.

## A First Look

Three lines take you from nothing to an API that runs on your computer, with no database to install:

```bash
orbel new shop --language php
cd shop
orbel start
```

## The Commands

| Command | What it does |
| --- | --- |
| `orbel new` | Creates a project in the language you choose |
| `orbel start` | Starts your API, its database and its background work together, and follows each change you save |
| `orbel make` | Writes a new domain, action, query, event or rule, with every file in its place |
| `orbel routes` | Shows each address of your API, who can call it, and what it refuses |
| `orbel test` | Runs your tests |
| `orbel check` | Formats your code, then checks that each layer uses only what it can, that no function or file is too big, that PHPStan finds no error, that the tests pass, that no package has a known vulnerability, and that nothing breaks the version that you approved. In a CI, it changes no file: it refuses code that is not formatted |
| `orbel approve` | Checks everything, shows which addresses open, close or change, then records what you approve |
| `orbel add` | Turns on a part of Orbel, such as the background work or the cache, with the table that it needs |
| `orbel docker` | Runs PostgreSQL, MySQL, Redis or Memcached in Docker, on your computer |
| `orbel docker init --production` | Writes the files that run your API on a server with Docker, in `deploy/` |
| `orbel update` | Updates Orbel in your project |

You need `orbel` on your computer and where your checks run automatically, but not on your server: there, the program of
your project works on its own.

## Checking a Change

With Rust, and the [shared checks](https://github.com/orbelhq/.github) next to this repository:

```bash
git clone https://github.com/orbelhq/.github ../.github
../.github/checks/rust/check --fix
cargo test
```

## Learning Orbel

The documentation lives on [orbelhq.com](https://orbelhq.com). To see what a project looks like, open the skeleton of
your language: [PHP](https://github.com/orbelhq/php), [Go](https://github.com/orbelhq/go),
[Rust](https://github.com/orbelhq/rust), [Node.js](https://github.com/orbelhq/node) or
[Kotlin](https://github.com/orbelhq/kotlin).

## Contributing

Thank you for considering contributing to Orbel! The
[contribution guide](https://github.com/orbelhq/.github/blob/main/CONTRIBUTING.md) explains how to
help, and what we expect from a change.

## Code of Conduct

To keep the Orbel community welcoming to all, please read and respect the
[Code of Conduct](https://github.com/orbelhq/.github/blob/main/CODE_OF_CONDUCT.md).

## Security Vulnerabilities

Please do not open a public issue for a security problem: follow the
[security policy](https://github.com/orbelhq/php-framework/security/policy).

## License

Orbel is open source software licensed under the [MIT license](LICENSE).
