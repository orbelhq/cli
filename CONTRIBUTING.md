# Contributing to the Orbel CLI

Thank you for helping. Work on your own fork, one branch per change, from the default branch `0.x`.

```bash
git clone https://github.com/<you>/cli.git && cd cli
git switch -c fix/project-lookup
cargo xtask check   # must pass
git commit -s -m "fix: find the project from a subfolder"
```

## Definition of done

- `cargo xtask check` passes: rustfmt, clippy pedantic, tests.
- Every behaviour change comes with a test in `tests/cli.rs`.
- No `unwrap`, `expect` or `panic` outside tests, no `unsafe`.

## Commits

A pull request holds exactly one commit, following Conventional Commits. The `Single commit` check
enforces it, and pull requests are merged with "Squash and merge".

New features start as an issue titled `RFC: ...` in the [core repository](https://github.com/orbelhq/php-framework/issues).
