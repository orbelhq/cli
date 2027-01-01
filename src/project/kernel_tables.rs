use std::collections::BTreeSet;
use std::fs;
use std::io;

use super::{KERNEL, Project};
use crate::failure::Failure;

const STUBS: &str = "src/Persistence/Migration/stubs";
const STUBS_OF_EVERY_PROJECT: &str = "src/Persistence/Migration/stubs/every-project";

/// The core keeps the text that creates each of its tables, and never runs it itself.
impl Project {
    pub(crate) fn migration_stub(&self, table: &str) -> Result<String, Failure> {
        let folder = if self.has_stub(STUBS_OF_EVERY_PROJECT, table) {
            STUBS_OF_EVERY_PROJECT
        } else {
            STUBS
        };

        self.stub(KERNEL, &stub_of(folder, table))
    }

    pub(crate) fn is_table_of_the_kernel(&self, table: &str) -> bool {
        [STUBS, STUBS_OF_EVERY_PROJECT]
            .iter()
            .any(|folder| self.has_stub(folder, table))
    }

    pub(crate) fn tables_of_every_project(&self) -> Result<BTreeSet<String>, Failure> {
        let folder = self.kernel_folder().join(STUBS_OF_EVERY_PROJECT);
        let failure = || Failure::during(format!("Cannot read {}", folder.display()));
        let files: Vec<_> = fs::read_dir(&folder)
            .and_then(Iterator::collect::<io::Result<_>>)
            .map_err(failure())?;

        Ok(files
            .iter()
            .filter_map(|file| table_of(&file.file_name().to_string_lossy()))
            .collect())
    }

    fn has_stub(&self, folder: &str, table: &str) -> bool {
        self.kernel_folder().join(stub_of(folder, table)).exists()
    }
}

fn stub_of(folder: &str, table: &str) -> String {
    format!("{folder}/create_{table}.sql")
}

fn table_of(file: &str) -> Option<String> {
    file.strip_prefix("create_")
        .and_then(|name| name.strip_suffix(".sql"))
        .map(str::to_owned)
}
