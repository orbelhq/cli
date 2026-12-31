use serde_json::{Map, Value, json};

use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;

pub(super) const FILE: &str = "copied-code.json";

/// The corrections of a package no longer reach the code that the project copied from it.
pub(super) struct CopiedCode {
    copies: Map<String, Value>,
}

impl CopiedCode {
    pub(super) fn read(project: &Project) -> Result<Self, Failure> {
        let folder = Folder::new(&project.root);

        if folder.may_lead_outside(FILE) {
            return Err(Failure::refused(format!(
                "{FILE} is a link, so it stays as it is."
            )));
        }

        let copies = folder.read(FILE)?.map_or(Ok(Map::new()), |text| {
            serde_json::from_str(&text)
                .map_err(Failure::during(format!("{FILE} is not valid JSON")))
        })?;

        Ok(Self { copies })
    }

    pub(super) fn with(mut self, folder: &str, origin: &Origin) -> String {
        self.copies.insert(
            folder.to_owned(),
            json!({"package": origin.package, "version": origin.version}),
        );

        format!("{:#}\n", Value::Object(self.copies))
    }
}

pub(super) struct Origin {
    pub(super) package: &'static str,
    pub(super) version: String,
}

impl Origin {
    pub(super) fn of(package: &'static str, project: &Project) -> Result<Self, Failure> {
        let version = project.installed_version(package)?;

        Ok(Self {
            package,
            version: version.trim_start_matches('v').to_owned(),
        })
    }

    pub(super) fn answer(&self, folder: &str) -> String {
        let Self { package, version } = self;

        format!("{FILE} is written: {folder} comes from {package} {version}.\n")
    }
}
