use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use crate::failure::Failure;

/// Where the skills go in a project. The person adds others there, under other names.
pub(super) const SKILLS: &str = ".agents/skills/";

/// The texts for AI tools that the installed kernel brings, so they always match its version.
pub(super) struct Given {
    /// The part of `AGENTS.md` that belongs to Orbel.
    pub(super) agents: String,
    /// The files that belong to Orbel as a whole, by their place in the project.
    pub(super) files: BTreeMap<String, String>,
}

impl Given {
    pub(super) fn read(kernel: &Path) -> Result<Self, Failure> {
        let folder = kernel.join("ai");

        if !folder.is_dir() {
            return Err(Failure::refused(format!(
                "The Orbel of this project brings no files for AI tools: {} is missing. Run: composer install",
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
        add_skills(&folder.join("skills"), SKILLS, &mut files)?;

        Ok(Self {
            agents: read(&folder.join("AGENTS.md"))?.trim().to_owned(),
            files,
        })
    }
}

fn add_skills(
    folder: &Path,
    place: &str,
    files: &mut BTreeMap<String, String>,
) -> Result<(), Failure> {
    let failed = || Failure::during(format!("Cannot read {}", folder.display()));

    for entry in fs::read_dir(folder).map_err(failed())? {
        let entry = entry.map_err(failed())?;
        let place = format!("{place}{}", entry.file_name().to_string_lossy());

        if entry.path().is_dir() {
            add_skills(&entry.path(), &format!("{place}/"), files)?;
        } else {
            files.insert(place, read(&entry.path())?);
        }
    }

    Ok(())
}

fn read(path: &Path) -> Result<String, Failure> {
    fs::read_to_string(path).map_err(Failure::during(format!("Cannot read {}", path.display())))
}
