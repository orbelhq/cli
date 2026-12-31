use std::collections::BTreeMap;

use super::package_tables;
use super::requested_methods::RequestedMethods;
use super::sign_in_methods_file::SignInMethodsFile;
use crate::failure::Failure;
use crate::folder::prepared_files::PreparedFiles;
use crate::project::Project;
use crate::project::migrations::MissingTables;

/// What new ways to sign in change in a project that already has its users.
pub(super) struct NewMethods<'project> {
    project: &'project Project,
    file: SignInMethodsFile,
    tables: MissingTables<'project>,
}

impl<'project> NewMethods<'project> {
    pub(super) fn read(
        project: &'project Project,
        domain: &str,
        requested: &RequestedMethods,
    ) -> Result<Self, Failure> {
        Ok(Self {
            project,
            file: SignInMethodsFile::read(project, domain)?.with(requested)?,
            tables: package_tables::missing_for(project, &requested.methods)?,
        })
    }

    pub(super) fn answer(&self) -> String {
        self.file.answer() + &self.tables.answer()
    }

    pub(super) fn write(self) -> Result<(), Failure> {
        let mut files = BTreeMap::from([(self.file.path.clone(), self.file.text)]);
        let places = self.tables.move_into(&mut files);

        PreparedFiles::write(&self.project.root, &files)?.move_to(&places, &[&self.file.path])
    }
}
