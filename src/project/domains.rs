use std::fs;
use std::io::ErrorKind;

use super::Project;
use crate::failure::Failure;

/// Only one domain has the file that a package reads.
pub(crate) fn domain_that_has(project: &Project, file: &str) -> Result<Option<String>, Failure> {
    let failure = || Failure::during("Cannot read src");
    let domains = match fs::read_dir(project.root.join("src")) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        domains => domains.map_err(failure())?,
    };

    for domain in domains {
        let domain = domain.map_err(failure())?;

        if domain.path().join(file).exists() {
            return Ok(Some(domain.file_name().to_string_lossy().into_owned()));
        }
    }

    Ok(None)
}
