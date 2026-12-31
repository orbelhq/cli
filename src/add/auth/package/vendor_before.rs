use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::{fs, process};

use super::copy::stopped;
use crate::failure::Failure;
use crate::folder::file;
use crate::watchdog::interruption::Interruption;

/// Composer can stop anywhere, so it works on a copy, and `vendor` waits in a folder of its own.
pub(super) struct VendorBefore {
    vendor: PathBuf,
    waiting: PathBuf,
}

impl VendorBefore {
    pub(super) const FOLDER: &str = "vendor";

    pub(super) fn keep(root: &Path, interruption: &Interruption) -> Result<Self, Failure> {
        let kept = Self {
            vendor: root.join(Self::FOLDER),
            waiting: root.join(format!(".orbel-vendor-{}", process::id())),
        };
        // An earlier run that was killed can have left the only good `vendor` there.
        fs::create_dir(&kept.waiting).map_err(Failure::during(format!(
            "Cannot write {}",
            kept.waiting.display()
        )))?;
        let copy = kept.waiting.join("copy");

        let replaced = file::copy_exactly(&kept.vendor, &copy, &|| interruption.is_received())
            .map_err(Failure::during("Cannot copy vendor"))
            .and_then(|()| kept.replace_with(&copy, &kept.before()));

        match replaced {
            Ok(()) => Ok(kept),
            // Only a program that wrote `vendor` in the meantime leaves the good one there.
            Err(failure) if kept.before().exists() => Err(failure),
            Err(failure) => {
                let failure = if interruption.is_received() {
                    stopped()
                } else {
                    failure
                };

                Err(failure.and(kept.delete()))
            }
        }
    }

    pub(super) fn put_back(self) -> Result<(), Failure> {
        self.replace_with(&self.before(), &self.waiting.join("after"))?;

        self.delete()
    }

    /// The copy has worked, so a file that another user owns cannot make it fail.
    pub(super) fn forget(self) -> String {
        self.delete().map_or_else(
            |_| {
                let folder = self.waiting.file_name().unwrap_or_default();

                format!(
                    "{} holds the old vendor folder. You can delete it.\n",
                    folder.display()
                )
            },
            |()| String::new(),
        )
    }

    fn delete(&self) -> Result<(), Failure> {
        file::delete_folder(&self.waiting).map_err(Failure::during(format!(
            "Cannot delete {}",
            self.waiting.display()
        )))
    }

    fn before(&self) -> PathBuf {
        self.waiting.join("before")
    }

    fn replace_with(&self, new: &Path, place_of_the_old: &Path) -> Result<(), Failure> {
        match fs::rename(&self.vendor, place_of_the_old) {
            Err(error) if error.kind() != ErrorKind::NotFound => Err(error),
            _ => fs::rename(new, &self.vendor)
                .or_else(|error| fs::rename(place_of_the_old, &self.vendor).and(Err(error))),
        }
        .map_err(Failure::during(format!(
            "Cannot move {} to vendor",
            new.display()
        )))
    }
}
