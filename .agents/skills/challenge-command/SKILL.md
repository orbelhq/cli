---
name: challenge-command
description: Challenges a command, an option, a question or a message of orbel before anyone writes it. Use as soon as somebody proposes, asks for, adds, changes or renames one, also when it is only an idea and when the request looks clear.
---

# Challenge a command

People learn a command once, and scripts repeat it for years. So challenge the idea, not the code, and do not defend it
because somebody asked for it.

Write first the exact lines that a person would type, with real values, and what the terminal answers. Then answer each
question on these lines, with what you read or ran:

1. **Whom does it serve?** The project of the person, never our cores. Could a command that exists do it? Is it for the
   computer, or for the server, where there is no `orbel`?
2. **Is it clear alone?** Give the lines, and nothing else, to an agent that does not know your work. Ask what each word
   does, and what changes on the computer. A wrong or hesitant answer is a wrong name, even when the word is correct
   English. If you cannot start one, say that nobody checked it.
3. **Can two words be confused?** Two values side by side can be read as one name, or swapped. Keep one value without a
   name, and give an option to each of the others.
4. **Does it look like its neighbors?** Compare it with every line of the help and of `README.md`. The same thing has
   the same word, the same option means the same thing everywhere, and two near words never name two things.
5. **What can be chosen?** Say what happens when nothing is chosen. If a person will want several values, accept them
   together. An option that everybody must write is a wrong default.
6. **Can it be undone?** What is added can be removed, with the matching word. Say what happens to the data, and ask
   before anything is lost.
7. **Does it work for the others?** Without Docker, with a database that is already installed, in each of the five
   languages, and without a terminal: an AI or a CI is never asked a question, it is told which option to add.
8. **What remains afterwards?** Say where the choice is written, and whether `start`, `check` and the next commands
   follow it. Run it twice, and over a file that the person changed.
9. **What if it fails?** Each error says what to type next, and gives an exit code that a script understands.

Then compare with the [guidelines for command lines](https://clig.dev) and with the official documentation of two known
tools that do the same thing. Open these pages, and give the links.

Answer in this order:

- What does not hold: the line, the question, and what somebody would understand by mistake. When everything holds, say
  "nothing to change" and stop there: do not invent a fault.
- Otherwise, two or three other forms, as lines to type, with where each word comes from.
- The one that you recommend, and what remains uncertain.

What a person types or reads is a decision: propose, and wait for the answer before you write it. When it is already
decided, keep it and say what bothers you.
