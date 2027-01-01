use std::collections::BTreeMap;

use super::composer_manifest::ComposerManifest;
use super::files_before::FilesBefore;
use super::phpunit_file;
use super::vendor_before::VendorBefore;
use crate::add::auth::PACKAGE;
use crate::composer;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::folder::prepared_files::PreparedFiles;
use crate::project::Project;
use crate::project::copied_code::{self, CopiedCode, Origin};
use crate::watchdog::interruption::Interruption;

const FOLDER: &str = "packages/auth";

/// What makes the project read the code of the package from its own folder.
pub(super) struct PackageCopy<'project> {
    project: &'project Project,
    manifest: String,
    new_packages: Vec<String>,
    phpunit: String,
    origin: Origin,
}

pub(super) fn refuse(project: &Project) -> Result<(), Failure> {
    let folder = Folder::new(&project.root);

    for place in [
        FOLDER,
        ComposerManifest::FILE,
        phpunit_file::FILE,
        VendorBefore::FOLDER,
    ] {
        if folder.may_lead_outside(place) {
            return Err(Failure::refused(format!(
                "{place} is a link, so it stays as it is."
            )));
        }
    }
    if project.root.join(FOLDER).exists() {
        return Err(Failure::refused(format!(
            "{FOLDER} already exists, so nothing was written."
        )));
    }

    CopiedCode::read(&project.root)?;
    ComposerManifest::read(&project.root)?;
    phpunit_file::with_the_tests_of(FOLDER, &folder)?;

    Ok(())
}

impl<'project> PackageCopy<'project> {
    pub(super) fn read(project: &'project Project) -> Result<Self, Failure> {
        let origin = Origin::of(PACKAGE, project)?;
        let manifest = ComposerManifest::read(&project.root)?;
        let package = ComposerManifest::read(&project.package_folder(PACKAGE))?;
        let new_packages = not_in_vendor(project, &manifest.missing_for_the_tests_of(&package))?;
        let manifest = manifest.with_a_copy(FOLDER, &package, &origin)?;

        Ok(Self {
            project,
            manifest,
            new_packages,
            phpunit: phpunit_file::with_the_tests_of(FOLDER, &Folder::new(&project.root))?,
            origin,
        })
    }

    /// The files are there before Composer starts: it reads them.
    pub(super) fn write(&self, interruption: &Interruption) -> Result<(), Failure> {
        let root = &self.project.root;
        let copied_code = CopiedCode::read(root)?.with(FOLDER, &self.origin);
        let before = FilesBefore::read(
            root,
            BTreeMap::from([
                (ComposerManifest::FILE, self.manifest.as_str()),
                (phpunit_file::FILE, &self.phpunit),
                (copied_code::FILE, &copied_code),
            ]),
        )?;
        self.write_the_folder(&copied_code)?;

        self.name_the_copy(interruption)
            .map_err(|failure| failure.and(before.put_back(FOLDER)))
    }

    pub(super) fn answer(&self) -> String {
        format!(
            "{FOLDER} is written: the code of {PACKAGE} and its tests. Your project now uses this \
             copy, so you can change it.\n\
             {} and {} now name {FOLDER}.\n\
             The corrections of {PACKAGE} no longer arrive in this copy.\n{}",
            ComposerManifest::FILE,
            phpunit_file::FILE,
            self.origin.answer(FOLDER)
        )
    }

    fn write_the_folder(&self, copied_code: &str) -> Result<(), Failure> {
        let files = BTreeMap::from([(copied_code::FILE.to_owned(), copied_code.to_owned())]);

        PreparedFiles::write(&self.project.root, &files)?
            .copy_folder(&self.project.package_folder(PACKAGE), FOLDER)?
            .move_to(&[FOLDER.to_owned()], &[copied_code::FILE])
    }

    fn name_the_copy(&self, interruption: &Interruption) -> Result<(), Failure> {
        let folder = Folder::new(&self.project.root);
        folder.write(ComposerManifest::FILE, &self.manifest)?;
        folder.write(phpunit_file::FILE, &self.phpunit)?;

        let new_packages = self.new_packages.iter().map(String::as_str);
        let words: Vec<_> = ["update", "--no-interaction", PACKAGE]
            .into_iter()
            .chain(new_packages)
            .collect();

        if composer::run(&self.project.root, &words, || interruption.is_received())? {
            return Ok(());
        }

        if interruption.is_received() {
            return Err(stopped());
        }

        Err(Failure::refused(format!(
            "Composer cannot use {FOLDER}, so everything is as it was. Correct what it says \
             above, then try again."
        )))
    }
}

pub(super) fn stopped() -> Failure {
    Failure::refused("The copy was stopped, so everything is as it was.")
}

/// Composer changes only what it is told to, so what the project already uses keeps its version.
fn not_in_vendor(
    project: &Project,
    packages: &BTreeMap<&str, &str>,
) -> Result<Vec<String>, Failure> {
    let installed = project.versions_in_vendor()?;
    let names = packages
        .keys()
        .filter(|name| !installed.contains_key(**name));

    Ok(names.map(|name| (*name).to_owned()).collect())
}
