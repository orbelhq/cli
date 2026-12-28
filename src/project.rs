use std::path::{Path, PathBuf};
use std::{env, fs};

use serde_json::Value;

use crate::failure::Failure;
use crate::settings::Settings;
use crate::version;

pub(crate) const KERNEL: &str = "orbel/php-framework";

/// A PHP project whose packages are installed, with a kernel that this command knows.
pub(crate) struct Project {
    pub(crate) root: PathBuf,
}

impl Project {
    /// Finds the project of the current folder, from this folder or one above.
    pub(crate) fn find() -> Result<Self, Failure> {
        let here = env::current_dir().map_err(Failure::during("Cannot read the current folder"))?;

        for folder in here.ancestors() {
            if is_project(folder)? {
                return Self::open(folder);
            }
        }

        Err(Failure::refused(
            "This folder is not in an Orbel project. Go to the folder of a project, then try again.",
        ))
    }

    fn open(root: &Path) -> Result<Self, Failure> {
        let kernel = root.join("vendor").join(KERNEL);
        let version = kernel_version(root)?
            .filter(|_| kernel.is_dir())
            .ok_or_else(|| {
                Failure::refused(
                    "The packages of this project are not installed. Run: composer install",
                )
            })?;

        version::check(&version)?;

        Ok(Self {
            root: root.to_owned(),
        })
    }

    /// Where the kernel that this project uses is installed.
    pub(crate) fn kernel(&self) -> PathBuf {
        self.root.join("vendor").join(KERNEL)
    }

    pub(crate) fn settings(&self) -> Result<Settings, Failure> {
        Settings::read(&self.root)
    }
}

fn is_project(folder: &Path) -> Result<bool, Failure> {
    let manifest = folder.join("composer.json");

    Ok(manifest.is_file()
        && read(&manifest)?
            .pointer("/require")
            .is_some_and(|all| all.get(KERNEL).is_some()))
}

fn kernel_version(root: &Path) -> Result<Option<String>, Failure> {
    let lock = root.join("composer.lock");

    if !lock.is_file() {
        return Ok(None);
    }

    let lock = read(&lock)?;
    let packages = lock
        .get("packages")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let kernel = packages
        .into_iter()
        .find(|package| text(package, "name") == Some(KERNEL));

    Ok(kernel
        .and_then(|package| text(package, "version"))
        .map(str::to_owned))
}

fn text<'json>(object: &'json Value, name: &str) -> Option<&'json str> {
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
