pub(crate) mod approval;
pub(crate) mod copied_code;
pub(crate) mod domains;
pub(crate) mod kernel_tables;
pub(crate) mod migration_folders;
pub(crate) mod migrations;
pub(crate) mod php_file;
pub(crate) mod shared_folder;
mod version;

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::{env, fs};

use serde_json::Value;

use crate::composer;
use crate::failure::Failure;
use crate::settings::Settings;

pub(crate) const KERNEL: &str = "orbel/framework";
pub(crate) const ORBEL: &str = "orbel/";

#[derive(Clone)]
pub(crate) struct Project {
    pub(crate) root: PathBuf,
}

impl Project {
    pub(crate) fn find() -> Result<Self, Failure> {
        Self::open(&folder_of_the_project()?)
    }

    pub(crate) fn open(root: &Path) -> Result<Self, Failure> {
        let project = Self::installed_in(root)?;
        version::check(&project.version_in_the_lock()?)?;

        Ok(project)
    }

    /// An older project opens too, since the update can change its version.
    pub(crate) fn find_to_update() -> Result<Self, Failure> {
        let project = Self::installed_in(&folder_of_the_project()?)?;
        let version = project.version_in_the_lock()?;

        if !version::is_older(&version) {
            version::check(&version)?;
        }

        Ok(project)
    }

    pub(crate) fn refuse_an_unknown_version(&self) -> Result<(), Failure> {
        version::check_after_update(&self.version_in_the_lock()?)
    }

    fn installed_in(root: &Path) -> Result<Self, Failure> {
        let project = Self {
            root: root.to_owned(),
        };

        project
            .kernel_folder()
            .is_dir()
            .then_some(project)
            .ok_or_else(not_installed)
    }

    pub(crate) fn versions_in_the_lock(&self) -> Result<BTreeMap<String, String>, Failure> {
        versions_in(&self.root.join("composer.lock"))
    }

    fn version_in_the_lock(&self) -> Result<String, Failure> {
        self.versions_in_the_lock()?
            .remove(KERNEL)
            .ok_or_else(not_installed)
    }

    pub(crate) fn kernel_folder(&self) -> PathBuf {
        self.package_folder(KERNEL)
    }

    pub(crate) fn stub(&self, package: &str, file: &str) -> Result<String, Failure> {
        let stub = self.package_folder(package).join(file);

        fs::read_to_string(&stub).map_err(|error| match error.kind() {
            ErrorKind::NotFound => Failure::refused(
                "The Orbel of this project is too old for this command. Run: orbel update",
            ),
            _ => Failure::during(format!("Cannot read {}", stub.display()))(error),
        })
    }

    pub(crate) fn package_folder(&self, package: &str) -> PathBuf {
        self.root.join("vendor").join(package)
    }

    pub(crate) fn has_installed(&self, package: &str) -> Result<bool, Failure> {
        Ok(self.package_folder(package).is_dir()
            && requires(&self.root.join("composer.json"), package)?)
    }

    /// The lock file can be ahead of the code in `vendor`.
    pub(crate) fn installed_version(&self, package: &str) -> Result<String, Failure> {
        self.versions_in_vendor()?
            .remove(package)
            .ok_or_else(not_installed)
    }

    pub(crate) fn versions_in_vendor(&self) -> Result<BTreeMap<String, String>, Failure> {
        versions_in(&self.root.join("vendor/composer/installed.json"))
    }

    pub(crate) fn settings(&self) -> Result<Settings, Failure> {
        Settings::read(&self.root)
    }
}

fn folder_of_the_project() -> Result<PathBuf, Failure> {
    let current_folder =
        env::current_dir().map_err(Failure::during("Cannot read the current folder"))?;

    for folder in current_folder.ancestors() {
        if is_project(folder)? {
            return Ok(folder.to_owned());
        }
    }

    Err(Failure::refused(
        "This folder is not in an Orbel project. Go to the folder of a project, then try again.",
    ))
}

fn is_project(folder: &Path) -> Result<bool, Failure> {
    let manifest = folder.join("composer.json");

    Ok(manifest.is_file() && requires(&manifest, KERNEL)?)
}

fn requires(manifest: &Path, package: &str) -> Result<bool, Failure> {
    Ok(read(manifest)?
        .pointer("/require")
        .is_some_and(|requirements| requirements.get(package).is_some()))
}

fn not_installed() -> Failure {
    Failure::refused(format!(
        "The packages of this project are not installed. Run: {}",
        composer::command_line("install")
    ))
}

fn versions_in(list: &Path) -> Result<BTreeMap<String, String>, Failure> {
    if !list.is_file() {
        return Ok(BTreeMap::new());
    }

    let list = read(list)?;
    let packages = ["packages", "packages-dev"]
        .into_iter()
        .filter_map(|name| list.get(name).and_then(Value::as_array));

    Ok(packages
        .flatten()
        .filter_map(|package| {
            let name = string_field(package, "name")?;
            let version = string_field(package, "version")?;

            Some((name.to_owned(), version.to_owned()))
        })
        .collect())
}

fn string_field<'json>(object: &'json Value, name: &str) -> Option<&'json str> {
    object.get(name).and_then(Value::as_str)
}

fn read(path: &Path) -> Result<Value, Failure> {
    let bytes =
        fs::read(path).map_err(Failure::during(format!("Cannot read {}", path.display())))?;

    serde_json::from_slice(&bytes).map_err(Failure::during(format!(
        "{} is not valid JSON",
        path.display()
    )))
}
