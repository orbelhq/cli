use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::failure::Failure;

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
                "The Orbel of this project brings no files for AI tools: {} is missing. Run: \
                 composer install",
                folder.display()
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
        add_skills(&folder.join("skills"), SKILLS_FOLDER, &mut files)?;

        Ok(Self {
            agents_section: read(&folder.join("AGENTS.md"))?.trim().to_owned(),
            files,
        })
    }
}

fn add_skills(
    folder: &Path,
    path: &str,
    files: &mut BTreeMap<String, String>,
) -> Result<(), Failure> {
    let read_failure = || Failure::during(format!("Cannot read {}", folder.display()));

    for entry in fs::read_dir(folder).map_err(read_failure())? {
        let entry = entry.map_err(read_failure())?;
        let path = format!("{path}{}", entry.file_name().to_string_lossy());

        if entry.path().is_dir() {
            add_skills(&entry.path(), &format!("{path}/"), files)?;
        } else {
            files.insert(path, read(&entry.path())?);
        }
    }

    Ok(())
}

fn read(path: &Path) -> Result<String, Failure> {
    fs::read_to_string(path).map_err(Failure::during(format!("Cannot read {}", path.display())))
}
