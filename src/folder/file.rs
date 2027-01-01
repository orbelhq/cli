use std::collections::BTreeMap;
use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, ErrorKind, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt, symlink};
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

/// The history of the package stays where Composer put it.
pub(crate) fn copy_below(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;

    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();

        if name == ".git" {
            continue;
        }
        if entry.file_type()?.is_dir() {
            copy_below(&entry.path(), &to.join(name))?;
        } else {
            fs::copy(entry.path(), to.join(name))?;
        }
    }

    Ok(())
}

pub(crate) fn copy_exactly(
    from: &Path,
    to: &Path,
    is_interrupted: &impl Fn() -> bool,
) -> io::Result<()> {
    if is_interrupted() {
        return Err(ErrorKind::Interrupted.into());
    }
    let metadata = fs::symlink_metadata(from)?;

    if metadata.is_symlink() {
        return symlink(fs::read_link(from)?, to);
    }
    if !metadata.is_dir() {
        return fs::copy(from, to).map(drop);
    }

    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        copy_exactly(&entry.path(), &to.join(entry.file_name()), is_interrupted)?;
    }

    // Last, because nothing can be written in a folder that is read-only.
    fs::set_permissions(to, metadata.permissions())
}

/// The standard library stops at a folder that is read-only.
pub(crate) fn delete_folder(folder: &Path) -> io::Result<()> {
    let mode = fs::metadata(folder)?.permissions().mode();
    fs::set_permissions(folder, Permissions::from_mode(mode | 0o700))?;

    for entry in fs::read_dir(folder)? {
        let entry = entry?;

        if entry.file_type()?.is_dir() {
            delete_folder(&entry.path())?;
        } else {
            fs::remove_file(entry.path())?;
        }
    }

    fs::remove_dir(folder)
}

pub(crate) fn accept_absence(deleted: io::Result<()>) -> io::Result<()> {
    match deleted {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        deleted => deleted,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn read_only_folder(name: &str) -> io::Result<PathBuf> {
        let root = std::env::temp_dir().join(format!("orbel-{name}-{}", process::id()));
        let folder = root.join("from/read-only");
        fs::create_dir_all(&folder)?;
        fs::write(folder.join("file"), [0xff])?;
        symlink("nowhere", folder.join("link"))?;
        fs::set_permissions(&folder, Permissions::from_mode(0o555))?;

        Ok(root)
    }

    #[test]
    fn copies_the_permissions_and_the_links() -> io::Result<()> {
        let root = read_only_folder("exactly")?;

        copy_exactly(&root.join("from"), &root.join("to"), &|| false)?;

        let copy = root.join("to/read-only");
        let mode = fs::metadata(&copy)?.permissions().mode();
        let content = fs::read(copy.join("file"))?;
        let link = fs::read_link(copy.join("link"))?;
        delete_folder(&root)?;
        assert_eq!(mode & 0o777, 0o555);
        assert_eq!(content, [0xff]);
        assert_eq!(link, Path::new("nowhere"));
        Ok(())
    }

    #[test]
    fn deletes_a_folder_that_is_read_only() -> io::Result<()> {
        let root = read_only_folder("deleted")?;

        delete_folder(&root)?;

        assert!(!root.exists());
        Ok(())
    }

    #[test]
    fn makes_the_checksum_that_the_standard_gives_for_abc() {
        assert_eq!(
            checksum(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }
}
