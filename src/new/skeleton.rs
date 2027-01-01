use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use jsonc_parser::ParseOptions;
use jsonc_parser::cst::CstRootNode;

use super::choice::Language;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::folder::file;

/// The repository that holds the first files of a project.
pub(super) struct Skeleton {
    pub(super) package: &'static str,
    pub(super) version: &'static str,
}

impl Skeleton {
    pub(super) fn of(language: Language) -> Self {
        match language {
            Language::Php => Self {
                package: "orbel/php",
                // The branch, until the version 4.0.0 is published.
                version: "4.x-dev",
            },
        }
    }
}

/// What speaks of Orbel and of its repository, never of the project.
const FOLDER_OF_THE_REPOSITORY: &str = ".github";
const FILES_OF_THE_REPOSITORY: [&str; 2] = ["LICENSE", "README.md"];
const FIELDS_OF_THE_PACKAGE: [&str; 5] = ["name", "description", "keywords", "homepage", "license"];
const MANIFEST: &str = "composer.json";

/// The project belongs to the person, so nothing in it still presents Orbel.
pub(super) fn remove_what_presents_orbel(root: &Path) -> Result<(), Failure> {
    let failure = || Failure::during(format!("Cannot prepare {}", root.display()));

    accept_absence(file::delete_folder(&root.join(FOLDER_OF_THE_REPOSITORY))).map_err(failure())?;
    for name in FILES_OF_THE_REPOSITORY {
        accept_absence(fs::remove_file(root.join(name))).map_err(failure())?;
    }

    let folder = Folder::new(root);
    let manifest = folder.read(MANIFEST)?.unwrap_or_default();

    folder.write(MANIFEST, &without_the_package(&manifest)?)
}

fn accept_absence(deleted: io::Result<()>) -> io::Result<()> {
    match deleted {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        deleted => deleted,
    }
}

fn without_the_package(manifest: &str) -> Result<String, Failure> {
    let text = CstRootNode::parse(manifest, &ParseOptions::default())
        .map_err(Failure::during(format!("Cannot read {MANIFEST}")))?;
    let fields = text.object_value();

    for name in FIELDS_OF_THE_PACKAGE {
        if let Some(field) = fields.as_ref().and_then(|fields| fields.get(name)) {
            field.remove();
        }
    }

    Ok(text.to_string())
}
