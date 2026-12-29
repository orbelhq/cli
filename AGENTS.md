# Write the orbel command

This repository is `orbel`, the command that people install once on their computer to build APIs with Orbel. It works on
the project of the person, never on our cores: PHP today, each other language when its core exists. These rules have no
exception. When one of them blocks you, stop and say so: it changes for everyone, or not at all.

## Never invent
- The rules of Orbel 4.0 decide what `orbel` does, and your task names those that it builds. What they do not say does
  not exist: ask. If you cannot read them, ask.
- Before you propose or write a command, an option, a question or a message, follow the skill `challenge-command`
  (`.agents/skills/challenge-command/SKILL.md`), each time, even when nobody asks. What a person types or reads never
  changes without a decision: propose, then wait.
- Open the source or the official documentation before you use a function, an option or a crate. Never write one from
  memory.
- Say what you ran and what it answered. What you did not run is "not checked", never "it works".
- Do what was asked, and nothing more: no option, no hook, no file "for later".

## The limits
The CI refuses what goes over, in the code and in the tests. The way out is a better design: the tricks of the last
column are refused too, by the CI or by the reader.

| Limit | When you reach it | Never |
| --- | --- | --- |
| 3 parameters; 7 to create a value | Name the value that groups those that go together, or split the function by responsibility | A map of named fields, a tuple, a field set before the real call |
| 30 lines in a function | Name one of its steps after what it does | `part1()` and `part2()`, two statements on one line |
| 2 levels of nesting | Send the abnormal case out first, or name the inner block | The same nesting hidden in closures |
| 10 paths, cognitive complexity of 15 | A `match`, an enum, or one function for each case | A long condition moved to a variable |
| 200 lines in a file | It has two reasons to change: the second gets its own module | A module that only holds the rest |
| 100 characters in a line, comments and texts included | Name a part of it, or write a shorter sentence | A name cut short |

A struct has no limit of fields. `self` is not counted as a parameter. Blank lines and comments do not count towards the
length of a function or a file. The unit tests of a file have their own 200 lines.

No `#[allow]`, `#[expect]`, `let _ =` in the place of an error, local configuration or `#[ignore]`.

## What the command does itself
- It reads and writes the files of the project, and starts its programs: `start`, `check`, `ai`. What needs the routes
  or the database of the project, such as `routes` or `jobs`, is asked of the program of the project.
- A word that it does not know goes to that program too, because a package can add one.
- There is no `orbel` on a server. Nothing that production needs can live here.
- `src/main.rs` reads the words, and a module does the work. Unit tests stay in the file that they test, and
  `tests/cli/` runs the real command on a small project.

## The person comes first
- A choice has a default that works without Docker, without a question and without an account. Docker comes only when
  the person asks for it.
- Never replace a file that the person changed, and ask before anything is lost.
- Never write outside the project, even through a link. Only `self-update` replaces something else, `orbel` itself, and
  a lock can stay in the temporary folder.
- Without a terminal, never wait for an answer: say which option to add, and stop.
- An error says what to do next, in one or two short sentences. The exit code is 1 when the work is refused, and 2 when
  the command is badly written.
- When `orbel` stops, even killed, no program that it started still runs.
- The help promises only what exists.
- Read a language with its own parser, never with a regular expression.

## Design
| Principle | Here, it means |
| --- | --- |
| Single responsibility | You can say what a type or a module does in one sentence, without "and" |
| Open/closed | A new language is a new type behind the same trait, not one more `if` in five files |
| Liskov substitution | A type keeps every promise of its trait: no "not supported", no caller that asks which one it has |
| Interface segregation | A trait has only the methods that its caller calls |
| Dependency inversion | `new` receives what it needs. No global or thread-local state |
| Don't repeat yourself, single source of truth | A rule, a number or a name is written once. The rest reads it |
| Rule of three | Two pieces that look alike may stay apart. The third time, name what they share |
| Keep it simple | You can follow a command from its words to its answer by reading the code |
| You aren't gonna need it | A trait has two implementations today, or hides what is outside. Otherwise it is a struct |
| Separation of concerns | `src/main.rs` reads the words, a module does the work. What the terminal shows is not mixed with the calculation |
| Law of Demeter | A method talks to what it holds, not to `a.b().c()`. The chain of an iterator or of an `Option` is one value |
| Tell, don't ask | The object that has the data decides. Do not read its state to decide for it |
| Command-query separation | A method changes something or answers. Never both, unless atomicity needs it: say why |
| Composition over inheritance | A struct holds what it uses. No `Deref` that imitates a parent class |
| Least privilege | Everything is private, then `pub(crate)`, until somebody needs it. What a person can type is small, and listed |
| Fail fast | A wrong value is refused where it enters. No error is swallowed |
| Least astonishment | The name says everything that the method does, side effects included |
| Boy scout rule | Leave the code that you touch cleaner. The rest goes in another pull request |
| No premature optimization | Choose the right algorithm first. Any other speed-up comes with a measure, before and after |

## Cost
- Know the cost of what you write, in time and in memory, for `n` files or `n` lines. Look up by key rather than search
  a list inside a loop: O(n), not O(n²).
- Read a file once, and ask git or another program once for all the files, never once for each file.
- Nothing grows without a limit, and a wait has an end.
- When a cost is not linear and cannot be, a comment gives it and says why.

## Rust
- The [API Guidelines](https://rust-lang.github.io/api-guidelines/) decide. Write Rust, never PHP or Java in Rust.
- An error is a value: `Result`, `?`, an enum for each kind of failure, and `From` to go from one to the other. No
  `unwrap`, `expect`, `panic!` or index that can stop the process.
- An identifier is a newtype, a state is an enum, and a `match` on it has no `_`: the compiler then shows
  each place to change.
- Borrow first. A `clone` has a reason, never "to please the compiler". No `unsafe`.
- `impl Trait` or a generic first, `Box<dyn Trait>` when the type is only known at run time. No `Box<dyn Any>`.
- A thread or a program that is started has an owner and an end.
- No `serde_json::Value` that travels: read the unknown value at the edge, and give it a type there.
- Methods of the same theme stay together. When a type has several families of them, each one has its own `impl` block,
  with one theme. This never excuses a type that is too big: that one becomes several types.

## Names and comments
- Plain English, whole words: `quantity`, not `qty`. No `get_` before the name of a field: `order.id()`. `as_`, `to_`
  and `into_` say what a conversion costs. The same thing has the same name everywhere.
- No name is invented. Take the first word that fits: the one of a standard, then of the language, then of the tools
  that everybody knows, otherwise a common word that says what the thing does. Replace a name that nobody understands
  without opening the code.
- Never Manager, Helper, Util, Common, Misc, Data, Impl, Base, even when a standard uses the word, nor a number that
  separates two versions.
- A number that means something is a constant with a name. A condition with several parts is a function with a name.
- No parameter that is true or false and chooses what a function does: write two functions, each with its name.
- A file reads from top to bottom: the most important first, then what it calls.
- The code explains itself: no comment by default, in the tests too. Before you write one, look for a better name. Keep
  it only for a reason that the code cannot show, and that a reader would get wrong without it. It is one short, precise
  sentence, in plain and correct English.
- Nothing here is public, so a doc comment only gives a reason too. No documentation file that nobody asked for.

## Tests
- Write the test first, and see it fail for the right reason. A corrected bug keeps the test that shows it.
- A test names the behavior: `refuses_a_project_without_a_lock_file`. It checks what the person sees, not how it is
  done.
- Test both sides of a limit, and the failure: a missing file, a command run twice, two projects at once.
- A test checks one thing, and needs no other test before it. A change of `check` has a case that is refused, and a near
  one that is accepted.
- Never change a test to make it pass, unless the rule itself changed. Then say it.

## Check
With the [shared checks](https://github.com/orbelhq/.github) next to this repository:

```bash
git clone https://github.com/orbelhq/.github ../.github
../.github/checks/rust/check --fix
cargo test --locked --workspace --all-features
```

Correct the cause of the first refusal, then start again until `check: OK`. A tool cannot judge the rest, so follow the
skill `review-change` (`.agents/skills/review-change/SKILL.md`) before you give your change.

Then say what changed, what you ran, and what remains uncertain. Merging and publishing belong to a maintainer.
