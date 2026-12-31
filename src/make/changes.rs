use std::collections::BTreeMap;

use super::taken_names;
use crate::failure::Failure;
use crate::folder::prepared_files::PreparedFiles;
use crate::project::Project;
use crate::project::php_file::PhpFile;

/// What a command writes in a domain that is already there: everything, or nothing.
pub(super) struct Changes {
    /// The place of each new file, then its text.
    pub(super) new: BTreeMap<String, String>,
    pub(super) changed: Vec<PhpFile>,
}

impl Changes {
    pub(super) fn write(self, project: &Project) -> Result<(), Failure> {
        let places: Vec<_> = self.new.keys().cloned().collect();
        places
            .iter()
            .try_for_each(|place| taken_names::refuse_what_is_there(project, place))?;

        let mut files = self.new;
        let replaced: Vec<_> = self.changed.iter().map(|file| file.path.as_str()).collect();
        files.extend(
            self.changed
                .iter()
                .map(|file| (file.path.clone(), file.text.clone())),
        );

        PreparedFiles::write(&project.root, &files)?.move_to(&places, &replaced)
    }
}
