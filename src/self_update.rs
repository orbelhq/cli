mod release;

use std::{env, fs};

use semver::Version;

use release::Release;

use crate::failure::Failure;
use crate::folder::file;

pub(crate) fn update() -> Result<String, Failure> {
    let program = env::current_exe()
        .and_then(fs::canonicalize)
        .map_err(Failure::during("Cannot find where orbel is installed"))?;

    if program.iter().any(|folder| folder == "Cellar") {
        return Err(Failure::refused(
            "Homebrew installed orbel. Run: brew upgrade orbel",
        ));
    }

    let current = current_version()?;
    let latest = Release::latest()?;

    if latest.version <= current {
        return Ok(format!("orbel {current} is the latest version.\n"));
    }

    file::replace(&program, &latest.download_program()?, 0o755).map_err(Failure::during(
        format!("Cannot write {}. Nothing was installed", program.display()),
    ))?;

    Ok(format!("orbel {} replaces {current}.\n", latest.version))
}

pub(crate) fn available_update() -> Result<Option<String>, Failure> {
    Ok(update_notice(
        &current_version()?,
        &Release::latest()?.version,
    ))
}

fn update_notice(current: &Version, latest: &Version) -> Option<String> {
    (latest > current)
        .then(|| format!("orbel {latest} is available. To install it: orbel self-update"))
}

fn current_version() -> Result<Version, Failure> {
    Version::parse(env!("CARGO_PKG_VERSION"))
        .map_err(Failure::during("Cannot read the version of orbel"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn announces_only_a_newer_version() {
        let current = Version::new(1, 2, 0);

        assert!(update_notice(&current, &Version::new(1, 10, 0)).is_some());
        assert_eq!(update_notice(&current, &current), None);
        assert_eq!(update_notice(&current, &Version::new(0, 5, 1)), None);
    }
}
