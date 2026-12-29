mod agents_file;
mod folder;
mod kernel_files;
mod lock_file;
mod report;

use agents_file::AgentsFile;
use folder::Folder;
use kernel_files::{KernelFiles, SKILLS_FOLDER};
use lock_file::LockFile;
use report::Report;

use crate::failure::Failure;
use crate::project::Project;

const AGENTS_FILE: &str = "AGENTS.md";
const CLAUDE_FILE: &str = "CLAUDE.md";
const AGENTS_IMPORT: &str = "@AGENTS.md";

pub(crate) fn sync(project: &Project) -> Result<String, Failure> {
    let kernel_files = KernelFiles::read(&project.kernel_folder())?;
    let folder = Folder::new(&project.root);
    let mut update = AiFilesUpdate {
        previous_lock: LockFile::read(&folder)?,
        new_lock: LockFile::default(),
        report: Report::default(),
        folder,
    };

    for (name, text) in &kernel_files.files {
        update.write_file(name, text)?;
    }

    update.write_agents(&kernel_files.agents_section)?;
    update.import_agents_in_claude()?;
    update.delete_obsolete_files(&kernel_files)?;
    // Last, so that a command that was cut can run again.
    update.new_lock.write(&update.folder)?;

    Ok(update.report.to_string())
}

struct AiFilesUpdate<'project> {
    folder: Folder<'project>,
    previous_lock: LockFile,
    new_lock: LockFile,
    report: Report,
}

impl AiFilesUpdate<'_> {
    fn write_file(&mut self, name: &str, text: &str) -> Result<(), Failure> {
        if self.skip_behind_a_link(name) {
            return Ok(());
        }

        let found = self.folder.read(name)?;

        if self.record_change(name, found.as_deref(), text) {
            self.folder.write(name, text)?;
        }

        Ok(())
    }

    fn write_agents(&mut self, section: &str) -> Result<(), Failure> {
        if self.skip_behind_a_link(AGENTS_FILE) {
            return Ok(());
        }

        let text = self.folder.read(AGENTS_FILE)?.unwrap_or_default();
        let found = AgentsFile::read(&text);

        if self.record_change(AGENTS_FILE, found.section, section) {
            self.folder
                .write(AGENTS_FILE, &found.with_section(section))?;
        }

        Ok(())
    }

    fn import_agents_in_claude(&mut self) -> Result<(), Failure> {
        if self.skip_behind_a_link(CLAUDE_FILE) {
            return Ok(());
        }

        let text = self.folder.read(CLAUDE_FILE)?;
        let text = text.as_deref().map(str::trim_end).unwrap_or_default();

        if text.lines().any(|line| line.trim() == AGENTS_IMPORT) {
            return Ok(());
        }

        let gap = if text.is_empty() { "" } else { "\n\n" };
        self.report.added += 1;
        self.folder
            .write(CLAUDE_FILE, &format!("{text}{gap}{AGENTS_IMPORT}\n"))
    }

    fn delete_obsolete_files(&mut self, kernel_files: &KernelFiles) -> Result<(), Failure> {
        // Anybody can edit the lock file, so its names are not trusted.
        let gone = self.previous_lock.names().filter(|name| {
            name.starts_with(SKILLS_FOLDER)
                && !kernel_files.files.contains_key(*name)
                && !self.folder.may_lead_outside(name)
        });

        for name in gone {
            match self.folder.read(name)? {
                Some(text) if self.previous_lock.is_unchanged(name, &text) => {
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

    fn record_change(&mut self, name: &str, found: Option<&str>, text: &str) -> bool {
        match found {
            Some(found) if found != text && !self.previous_lock.is_unchanged(name, found) => {
                self.new_lock.keep_checksum_of(name, &self.previous_lock);
                self.report.kept.push(format!(
                    "{name}, that you changed. To take the text of Orbel again, delete {}, then \
                     run: orbel ai sync",
                    if name == AGENTS_FILE {
                        "its part, with its two marks"
                    } else {
                        "this file"
                    }
                ));

                return false;
            }
            Some(found) => self.report.updated += usize::from(found != text),
            None => self.report.added += 1,
        }

        self.new_lock.record(name, text);

        found != Some(text)
    }

    fn skip_behind_a_link(&mut self, name: &str) -> bool {
        let is_behind_a_link = self.folder.may_lead_outside(name);

        if is_behind_a_link {
            self.new_lock.keep_checksum_of(name, &self.previous_lock);
            self.report.kept.push(format!(
                "{name}, behind a link that could lead out of the project."
            ));
        }

        is_behind_a_link
    }
}
