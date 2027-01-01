use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::composer;
use crate::failure::Failure;
use crate::folder::file;

pub(super) const SKILLS_FOLDER: &str = ".agents/skills/";

pub(super) struct KernelFiles {
    pub(super) agents_section: String,
    /// Each text, by its path in the project.
    pub(super) files: BTreeMap<String, String>,
}

impl KernelFiles {
    pub(super) fn read(kernel: &Path) -> Result<Self, Failure> {
        let folder = kernel.join("ai");

        if !folder.is_dir() {
            return Err(Failure::refused(format!(
                "The Orbel of this project brings no files for AI tools: {} is missing. Run: {}",
                folder.display(),
                composer::command_line("install")
            )));
        }

        let mut files = BTreeMap::from([
            (
                ".agents/kernel.md".to_owned(),
                read(&folder.join("kernel.md"))?,
            ),
            (
                ".claude/agents/reviewer.md".to_owned(),
                read(&folder.join("reviewer.md"))?,
            ),
        ]);
        file::read_below(&folder.join("skills"), SKILLS_FOLDER, &mut files)?;

        Ok(Self {
            agents_section: read(&folder.join("AGENTS.md"))?.trim().to_owned(),
            files,
        })
    }
}

fn read(path: &Path) -> Result<String, Failure> {
    fs::read_to_string(path).map_err(Failure::during(format!("Cannot read {}", path.display())))
}
