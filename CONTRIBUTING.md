# Contributing to the Orbel Command

Thank you for helping. This guide is for `orbel`, the command that works with projects in every language of Orbel.

## How to Help

- **Share a need, or report a bug.** Open an [issue](https://github.com/orbelhq/php-framework/issues) and say that it is
  about the command. All issues go there, whatever the repository. For a bug, give the command you typed, what it
  answered, and your system.
- **Send a change.** Open an issue before you write the code, so that we agree on the design first.
  The [shared guide](https://github.com/orbelhq/.github/blob/main/CONTRIBUTING.md#send-a-change) then gives the steps,
  from your fork to the merge.

For a security problem, never open a public issue: follow the
[security policy](https://github.com/orbelhq/php-framework/security/policy).

## Command or Core?

- What reads or writes the files of a project goes here, such as creating, checking or adding a package. It is written
  once, for every language.
- What runs the API or touches its database goes in the core of each language, because a server needs it without this
  command. `orbel` only passes the request on.

## What We Expect from the Code

- **The style of Rust.** `rustfmt`, and Clippy without a warning. No warning is silenced, and there is no `unsafe` code.
- **The same words in every language.** A command does the same thing in PHP, Go, Rust, Node.js and Kotlin, and is
  tested on the five.
- **Linux, macOS and Windows.** A change works on the three.
- **Clear errors.** A command that fails says what to fix, and returns an error code.
- **Nothing is lost.** A command never overwrites a file that someone changed.
- **The simplest form.** Three parameters at most, short functions, and no useless layer.
- **The standard library first,** then a recognized library, then our own code.
- **The test before the code,** and it fails first.

## Commits

- `main` is the only long-lived branch, and is always ready to be released. Start your branch from it. A release is a
  tag.
- One pull request holds one change, in one commit that follows
  [Conventional Commits](https://www.conventionalcommits.org).
- Sign off your commits with `git commit -s`: contributions are accepted under the
  [Developer Certificate of Origin](https://developercertificate.org).
- Everyone who takes part follows the
  [Code of Conduct](https://github.com/orbelhq/.github/blob/main/CODE_OF_CONDUCT.md).
