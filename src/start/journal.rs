use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, IsTerminal, Read, Write};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::log_line::readable;
use crate::failure::Failure;

const FOLDER: &str = ".orbel";
/// A line that never ends must not fill the memory.
const LONGEST_LINE: u64 = 64 * 1024;

pub(super) struct Journal {
    file: Mutex<File>,
    pub(super) is_read_by_a_person: bool,
}

impl Journal {
    pub(super) fn open(root: &Path) -> Result<Self, Failure> {
        let folder = root.join(FOLDER);

        fs::create_dir_all(&folder)
            .and_then(|()| fs::write(folder.join(".gitignore"), "*\n"))
            .and_then(|()| File::create(folder.join("start.log")))
            .map(|file| Self {
                file: Mutex::new(file),
                is_read_by_a_person: io::stdout().is_terminal(),
            })
            .map_err(Failure::during(format!(
                "Cannot write in {}",
                folder.display()
            )))
    }

    pub(super) fn say(&self, text: &str) -> Result<(), Failure> {
        self.write(&format!("{text}\n"))
            .map_err(Failure::during("Cannot write the journal"))
    }

    /// The command itself shows the failure when it ends.
    pub(super) fn keep(&self, failure: &Failure) -> Result<(), Failure> {
        writeln!(self.file(), "{failure}").map_err(Failure::during("Cannot write the journal"))
    }

    pub(super) fn follow(&self, output: impl Read) -> io::Result<()> {
        let mut output = BufReader::new(output);
        let mut line = Vec::new();

        while output
            .by_ref()
            .take(LONGEST_LINE)
            .read_until(b'\n', &mut line)?
            > 0
        {
            let text = String::from_utf8_lossy(&line);
            let text = text.trim_end_matches('\n');

            self.write(&if self.is_read_by_a_person {
                readable(text)
            } else {
                format!("{text}\n")
            })?;
            line.clear();
        }

        Ok(())
    }

    /// One lock for both writes keeps the lines in the same order.
    fn write(&self, text: &str) -> io::Result<()> {
        let mut file = self.file();

        file.write_all(text.as_bytes())?;
        io::stdout().write_all(text.as_bytes())
    }

    fn file(&self) -> MutexGuard<'_, File> {
        self.file.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
