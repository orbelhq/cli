use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;
use std::{env, process};

use semver::Version;

use crate::failure::Failure;
use crate::release::Release;

/// Replaces this command with its latest version, and says what was done.
pub(crate) fn update() -> Result<String, Failure> {
    let program = env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(Failure::during("Cannot find where orbel is installed"))?;

    // Homebrew keeps its own list of what it installed.
    if program.iter().any(|folder| folder == "Cellar") {
        return Err(Failure::refused(
            "Homebrew installed orbel. Run: brew upgrade orbel",
        ));
    }

    let current = current()?;
    let latest = Release::latest()?;

    if latest.version <= current {
        return Ok(format!("orbel {current} is the latest version.\n"));
    }

    replace(&program, &latest.program()?).map_err(Failure::during(format!(
        "Cannot write {}. Nothing was installed",
        program.display()
    )))?;

    Ok(format!("orbel {} replaces {current}.\n", latest.version))
}

/// Says that a newer version exists. Only the person decides to install it.
pub(crate) fn news() -> Result<Option<String>, Failure> {
    Ok(announcement(&current()?, &Release::latest()?.version))
}

fn announcement(current: &Version, latest: &Version) -> Option<String> {
    (latest > current)
        .then(|| format!("orbel {latest} is available. To install it: orbel self-update"))
}

fn current() -> Result<Version, Failure> {
    Version::parse(env!("CARGO_PKG_VERSION"))
        .map_err(Failure::during("Cannot read the version of orbel"))
}

/// The new file takes the place of the old one at once, so orbel is never half written.
fn replace(program: &Path, content: &[u8]) -> io::Result<()> {
    let new = program.with_file_name(format!(".orbel-{}", process::id()));

    let replaced = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o755)
        .open(&new)
        .and_then(|mut file| file.write_all(content).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&new, program));

    if replaced.is_err() && new.exists() {
        fs::remove_file(&new)?;
    }

    replaced
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn announces_only_a_newer_version() {
        let current = Version::new(1, 2, 0);

        assert!(announcement(&current, &Version::new(1, 10, 0)).is_some());
        assert_eq!(announcement(&current, &current), None);
        assert_eq!(announcement(&current, &Version::new(0, 5, 1)), None);
    }
}
