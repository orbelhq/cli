use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::process;

use sha2::{Digest, Sha256};

use crate::failure::Failure;

/// A reader never sees the file half written.
pub(crate) fn replace(path: &Path, content: &[u8], mode: u32) -> io::Result<()> {
    let temporary = path.with_file_name(format!(".orbel-{}", process::id()));

    let replaced = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&temporary)
        .and_then(|mut file| file.write_all(content).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&temporary, path));

    if replaced.is_err() && temporary.exists() {
        fs::remove_file(&temporary)?;
    }

    replaced
}

pub(crate) fn checksum(content: &[u8]) -> String {
    Sha256::digest(content)
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 15])
        .filter_map(|digit| char::from_digit(digit.into(), 16))
        .collect()
}

/// Each path starts with the one that is given, so the caller chooses where the files go.
pub(crate) fn read_below(
    folder: &Path,
    path: &str,
    files: &mut BTreeMap<String, String>,
) -> Result<(), Failure> {
    let read_failure = || Failure::during(format!("Cannot read {}", folder.display()));

    for entry in fs::read_dir(folder).map_err(read_failure())? {
        let entry = entry.map_err(read_failure())?;
        let path = format!("{path}{}", entry.file_name().to_string_lossy());

        if entry.path().is_dir() {
            read_below(&entry.path(), &format!("{path}/"), files)?;
        } else {
            let file = entry.path();
            let text = fs::read_to_string(&file)
                .map_err(Failure::during(format!("Cannot read {}", file.display())))?;
            files.insert(path, text);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_the_checksum_that_the_standard_gives_for_abc() {
        assert_eq!(
            checksum(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
