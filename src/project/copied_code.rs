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

    pub(crate) fn copies(&self) -> Result<Vec<Copy>, Failure> {
        self.copies
            .iter()
            .map(|(folder, copy)| {
                Copy::read(folder, copy).ok_or_else(|| {
                    Failure::refused(format!(
                        "{FILE} does not say which package and which version {folder} comes from."
                    ))
                })
            })
            .collect()
    }

    /// With `--copy`, the code of the package itself is in the project.
    pub(crate) fn holds_the_package(&self, package: &str) -> bool {
        self.copies.iter().any(|(folder, copy)| {
            folder.starts_with(PACKAGES)
                && copy.get("package").and_then(Value::as_str) == Some(package)
        })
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

pub(crate) struct Copy {
    pub(crate) folder: String,
    pub(crate) origin: Origin,
    /// The advisories that the person corrected here.
    pub(crate) corrected: Vec<String>,
}

impl Copy {
    fn read(folder: &str, copy: &Value) -> Option<Self> {
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let corrected = copy
            .get("corrected")
            .map_or(Some(Vec::new()), |advisories| {
                advisories.as_array()?.iter().map(text).collect()
            })?;

        Some(Self {
            folder: folder.to_owned(),
            origin: Origin {
                package: text(copy.get("package")?)?,
                version: text(copy.get("version")?)?,
            },
            corrected,
        })
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Origin {
    pub(crate) package: String,
    pub(crate) version: String,
}

impl Origin {
    pub(crate) fn of(package: &str, project: &Project) -> Result<Self, Failure> {
        let version = project.installed_version(package)?;

        Ok(Self {
            package: package.to_owned(),
            version: version.trim_start_matches('v').to_owned(),
        })
    }

    pub(crate) fn answer(&self, folder: &str) -> String {
        let Self { package, version } = self;

        format!("{FILE} is written: {folder} comes from {package} {version}.\n")
    }
}
