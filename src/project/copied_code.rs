use std::path::Path;

use serde_json::{Map, Value, json};

use super::Project;
use crate::failure::Failure;
use crate::folder::Folder;

pub(crate) const FILE: &str = "copied-code.json";
pub(crate) const PACKAGES: &str = "packages";

/// Production never runs these folders of a copied package.
pub(crate) fn is_left_alone(folder: &str) -> bool {
    matches!(folder, "tests" | "vendor")
}

/// The corrections of a package no longer reach the code that the project copied from it.
pub(crate) struct CopiedCode {
    copies: Map<String, Value>,
}

impl CopiedCode {
    pub(crate) fn read(root: &Path) -> Result<Self, Failure> {
        let folder = Folder::new(root);

        if folder.may_lead_outside(FILE) {
            return Err(Failure::refused(format!(
                "{FILE} is a link, so it stays as it is."
            )));
        }

        let copies = folder.read(FILE)?.map_or(Ok(Map::new()), |text| {
            serde_json::from_str(&text).map_err(Failure::during(format!("Cannot read {FILE}")))
        })?;

        Ok(Self { copies })
    }

    pub(crate) fn names(&self, folder: &str) -> bool {
        self.copies.contains_key(folder)
    }

    pub(crate) fn with(mut self, folder: &str, origin: &Origin) -> String {
        self.copies.insert(
            folder.to_owned(),
            json!({"package": origin.package, "version": origin.version}),
        );

        format!("{:#}\n", Value::Object(self.copies))
    }
}

pub(crate) struct Origin {
    pub(crate) package: &'static str,
    pub(crate) version: String,
}

impl Origin {
    pub(crate) fn of(package: &'static str, project: &Project) -> Result<Self, Failure> {
        let version = project.installed_version(package)?;

        Ok(Self {
            package,
            version: version.trim_start_matches('v').to_owned(),
        })
    }

    pub(crate) fn answer(&self, folder: &str) -> String {
        let Self { package, version } = self;

        format!("{FILE} is written: {folder} comes from {package} {version}.\n")
    }
}
