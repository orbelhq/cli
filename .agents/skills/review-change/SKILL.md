---
name: review-change
description: Reviews a change of the orbel command for what the tools cannot see, such as an invented behavior, a project refused by mistake, or a file of the person that is lost. Use before each commit and each pull request.
---

# Review a change

The checks already refuse sizes, forbidden words and silenced tools. Read `git status --short`, `git diff origin/main`
and each new file, then look for the rest in this order:

1. **Invented.** For each new command, option, message, file and rule of `check`: which sentence of the task or of the
   rules asks for it? Without a sentence, take it away. Can a line, a parameter or a file go away without losing
   anything? What a person types or reads goes through `challenge-command`.
2. **From memory.** For each outside function, option and crate: where did you read it? Open it again when you do not
   know.
3. **In real life.** Build the command, and run it on small projects of your own, in a temporary folder. Try the usual
   case, a mistake, twice in a row, from a folder inside the project, and without a terminal. Then freeze the program or
   the server that it waits for: what ends the wait? For `check`, look for both errors: a correct project that is
   refused, and a violation that passes.
4. **What belongs to the person.** Does it write outside the project, follow a link that leaves it, replace a file that
   they changed, or show a secret? Does a program that it started still run after it, even when it is killed?
5. **A test that proves nothing.** For each new test, change the line of `src/` that it protects, run it, and put the
   line back. It must fail.
6. **Gone around.** Did a limit make the code harder to read: a step that has no meaning of its own, a module that only
   holds the rest, a tuple that carries named things? Improve the design. Then take each principle of `AGENTS.md`, and
   name the one that you doubt.
7. **Hard to read, or slow.** Look for a line that does several things, a type with two roles, and a file that is read
   again for each other file.
8. **Names and comments.** Give the new names, without the code, to an agent that does not know the change, and ask what
   each one does. If you cannot start one, look for the names that you had to open a file to understand. Replace each
   name that was not clear. Take each comment away: without it, does a reader get something wrong? Without a yes, it
   stays away.
9. **What was said.** Does the help promise only what exists? Does each "it works" have a command and its answer?
   Otherwise write "not checked".

Give a list, the most serious first: file, line, what is wrong, how to correct it. Say "nothing to correct" when it is
so: do not invent a fault. Save `git diff` in a temporary file before step 5: it must be the same at the end of the
review. Whoever corrects then has the corrections reviewed, as a new change, until there is nothing to correct: a
correction can break something else.
