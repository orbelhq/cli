use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, IsTerminal, Read, Write};
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use super::log_line::readable;
use crate::failure::Failure;

const LOG_FOLDER: &str = ".orbel";
/// A line that never ends must not fill the memory.
const MAX_LINE_LENGTH: u64 = 64 * 1024;

pub(super) struct StartLog {
    file: Mutex<File>,
    pub(super) is_terminal: bool,
}

impl StartLog {
    pub(super) fn open(root: &Path) -> Result<Self, Failure> {
        let folder = root.join(LOG_FOLDER);

        fs::create_dir_all(&folder)
            .and_then(|()| fs::write(folder.join(".gitignore"), "*\n"))
            .and_then(|()| File::create(folder.join("start.log")))
            .map(|file| Self {
                file: Mutex::new(file),
                is_terminal: io::stdout().is_terminal(),
            })
            .map_err(Failure::during(format!(
                "Cannot write in {}",
                folder.display()
            )))
    }

    pub(super) fn write_line(&self, text: &str) -> Result<(), Failure> {
        self.write(&format!("{text}\n"))
            .map_err(Failure::during("Cannot write the log"))
    }

    /// The command itself shows the failure when it ends.
    pub(super) fn write_failure(&self, failure: &Failure) -> Result<(), Failure> {
        writeln!(self.file(), "{failure}").map_err(Failure::during("Cannot write the log"))
    }

    pub(super) fn copy_lines(&self, output: impl Read) -> io::Result<()> {
        let mut output = BufReader::new(output);
        let mut line = Vec::new();

        while output
            .by_ref()
            .take(MAX_LINE_LENGTH)
            .read_until(b'\n', &mut line)?
            > 0
        {
            let text = String::from_utf8_lossy(&line);
            let text = text.trim_end_matches('\n');

            self.write(&if self.is_terminal {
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
