mod agents;
mod folder;
mod given;
mod lock;
mod report;

use agents::Agents;
use folder::Folder;
use given::{Given, SKILLS};
use lock::Lock;
use report::Report;

use crate::failure::Failure;
use crate::project::Project;

const AGENTS: &str = "AGENTS.md";
const CLAUDE: &str = "CLAUDE.md";
const IMPORT: &str = "@AGENTS.md";

/// Writes the files for AI tools, repairs them, or brings them up to date, and says what was done.
pub(crate) fn ai(project: &Project) -> Result<String, Failure> {
    let given = Given::read(&project.kernel())?;
    let folder = Folder::of(&project.root);
    let mut update = Update {
        old: Lock::read(&folder)?,
        new: Lock::default(),
        report: Report::default(),
        folder,
    };

    for (name, text) in &given.files {
        update.file(name, text)?;
    }

    update.agents(&given.agents)?;
    update.claude()?;
    update.delete_all_but(&given)?;
    // Last, so that a command that was cut starts again from what the files really are.
    update.new.write(&update.folder)?;

    Ok(update.report.to_string())
}

struct Update<'project> {
    folder: Folder<'project>,
    old: Lock,
    new: Lock,
    report: Report,
}

impl Update<'_> {
    fn file(&mut self, name: &str, text: &str) -> Result<(), Failure> {
        if self.is_behind_a_link(name) {
            return Ok(());
        }

        let found = self.folder.read(name)?;

        if self.takes(name, found.as_deref(), text) {
            self.folder.write(name, text)?;
        }

        Ok(())
    }

    fn agents(&mut self, part: &str) -> Result<(), Failure> {
        if self.is_behind_a_link(AGENTS) {
            return Ok(());
        }

        let text = self.folder.read(AGENTS)?.unwrap_or_default();
        let found = Agents::read(&text);

        if self.takes(AGENTS, found.part, part) {
            self.folder.write(AGENTS, &found.with(part))?;
        }

        Ok(())
    }

    /// This file belongs to the person. It only needs the line that sends to `AGENTS.md`.
    fn claude(&mut self) -> Result<(), Failure> {
        if self.is_behind_a_link(CLAUDE) {
            return Ok(());
        }

        let text = self.folder.read(CLAUDE)?;
        let text = text.as_deref().map(str::trim_end).unwrap_or_default();

        if text.lines().any(|line| line.trim() == IMPORT) {
            return Ok(());
        }

        let gap = if text.is_empty() { "" } else { "\n\n" };
        self.report.added += 1;
        self.folder.write(CLAUDE, &format!("{text}{gap}{IMPORT}\n"))
    }

    /// Deletes the skills that Orbel wrote and no longer gives.
    fn delete_all_but(&mut self, given: &Given) -> Result<(), Failure> {
        // A person can write in the lock file too, so its names are not trusted.
        let gone = self.old.names().filter(|name| {
            name.starts_with(SKILLS)
                && !given.files.contains_key(*name)
                && !self.folder.may_leave(name)
        });

        for name in gone {
            match self.folder.read(name)? {
                Some(text) if self.old.knows(name, &text) => {
                    self.folder.delete(name)?;
                    self.report.deleted += 1;
                }
                Some(_) => self.report.kept.push(format!(
                    "{name}, that you changed. Orbel no longer gives it, so it is yours now."
                )),
                None => {}
            }
        }

        Ok(())
    }

    /// Whether the text of Orbel must be written there: never over what a person wrote.
    fn takes(&mut self, name: &str, found: Option<&str>, text: &str) -> bool {
        match found {
            Some(found) if found != text && !self.old.knows(name, found) => {
                self.new.keep(name, &self.old);
                self.report.kept.push(format!(
                    "{name}, that you changed. To take the text of Orbel again, delete {}, then run: orbel ai",
                    if name == AGENTS { "its part, with its two marks" } else { "this file" }
                ));

                return false;
            }
            Some(found) => self.report.updated += usize::from(found != text),
            None => self.report.added += 1,
        }

        self.new.add(name, text);

        found != Some(text)
    }

    fn is_behind_a_link(&mut self, name: &str) -> bool {
        let is_behind = self.folder.may_leave(name);

        if is_behind {
            self.new.keep(name, &self.old);
            self.report.kept.push(format!(
                "{name}, behind a link that could lead out of the project."
            ));
        }

        is_behind
    }
}
