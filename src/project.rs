use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::{env, fs};

use serde_json::Value;

use crate::failure::Failure;
use crate::settings::Settings;
use crate::version;

pub(crate) const KERNEL: &str = "orbel/framework";

pub(crate) struct Project {
    pub(crate) root: PathBuf,
}

impl Project {
    pub(crate) fn find() -> Result<Self, Failure> {
        let current_folder =
            env::current_dir().map_err(Failure::during("Cannot read the current folder"))?;

        for folder in current_folder.ancestors() {
            if is_project(folder)? {
                return Self::open(folder);
            }
        }

        Err(Failure::refused(
            "This folder is not in an Orbel project. Go to the folder of a project, then try \
             again.",
        ))
    }

    fn open(root: &Path) -> Result<Self, Failure> {
        let kernel = root.join("vendor").join(KERNEL);
        let version = version_in(&root.join("composer.lock"), KERNEL)?
            .filter(|_| kernel.is_dir())
            .ok_or_else(not_installed)?;

        version::check(&version)?;

        Ok(Self {
            root: root.to_owned(),
        })
    }

    pub(crate) fn kernel_folder(&self) -> PathBuf {
        self.package_folder(KERNEL)
    }

    /// The core keeps the text that creates each of its tables, and never runs it itself.
    pub(crate) fn migration_stub(&self, table: &str) -> Result<String, Failure> {
        let folder = "src/Persistence/Migration/stubs";

        self.stub(KERNEL, &format!("{folder}/create_{table}.sql"))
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
        let installed = self.root.join("vendor/composer/installed.json");

        version_in(&installed, package)?.ok_or_else(not_installed)
    }

    pub(crate) fn settings(&self) -> Result<Settings, Failure> {
        Settings::read(&self.root)
    }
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
    Failure::refused("The packages of this project are not installed. Run: composer install")
}

fn version_in(list: &Path, name: &str) -> Result<Option<String>, Failure> {
    if !list.is_file() {
        return Ok(None);
    }

    let list = read(list)?;
    let packages = list
        .get("packages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let package = packages
        .into_iter()
        .find(|package| string_field(package, "name") == Some(name));

    Ok(package
        .and_then(|package| string_field(package, "version"))
        .map(str::to_owned))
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
