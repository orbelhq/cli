use std::env::consts::{ARCH, OS};
use std::io::ErrorKind;
use std::process::Command;

use semver::Version;
use sha2::{Digest, Sha256};

use crate::failure::Failure;

const PAGE: &str = "https://github.com/orbelhq/cli/releases";
const FINGERPRINTS: &str = "SHA256SUMS";

/// A published version of this command.
pub(crate) struct Release {
    pub(crate) version: Version,
}

impl Release {
    /// The latest one, without the trial versions. GitHub gives it by sending to its page.
    pub(crate) fn latest() -> Result<Self, Failure> {
        let page = curl(
            &[
                "--max-time",
                "5",
                "--output",
                "/dev/null",
                "--write-out",
                "%{url_effective}",
            ],
            "latest",
        )?;
        let page = String::from_utf8_lossy(&page);

        page.strip_prefix(&format!("{PAGE}/tag/v"))
            .and_then(|version| Version::parse(version.trim()).ok())
            .map(|version| Self { version })
            .ok_or_else(|| {
                Failure::refused(format!("There is no published version of orbel at {PAGE}."))
            })
    }

    /// The program for this machine. It is given only when its fingerprint is the published one.
    pub(crate) fn program(&self) -> Result<Vec<u8>, Failure> {
        let name = format!("orbel-{OS}-{ARCH}");
        let fingerprints = self.download(FINGERPRINTS)?;
        let expected =
            published(&String::from_utf8_lossy(&fingerprints), &name).ok_or_else(|| {
                Failure::refused(format!("orbel {} has no program {name}.", self.version))
            })?;
        let program = self.download(&name)?;

        if fingerprint(&program) != expected {
            return Err(Failure::refused(format!(
                "The file {name} that was received is not the one that was published. Nothing was installed. Try again."
            )));
        }

        Ok(program)
    }

    fn download(&self, name: &str) -> Result<Vec<u8>, Failure> {
        curl(
            &["--max-time", "300", "--max-filesize", "100000000"],
            &format!("download/v{}/{name}", self.version),
        )
    }
}

/// The SHA-256 of a file, in hexadecimal.
fn fingerprint(content: &[u8]) -> String {
    Sha256::digest(content)
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 15])
        .filter_map(|digit| char::from_digit(digit.into(), 16))
        .collect()
}

/// Finds the line `<fingerprint>  <name>`, as `sha256sum` writes it.
fn published(lines: &str, name: &str) -> Option<String> {
    lines
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find(|(_, found)| *found == name)
        .map(|(fingerprint, _)| fingerprint.to_owned())
}

fn curl(options: &[&str], place: &str) -> Result<Vec<u8>, Failure> {
    let address = format!("{PAGE}/{place}");
    let output = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
        ])
        .args(options)
        .arg(&address)
        .output()
        .map_err(|error| match error.kind() {
            ErrorKind::NotFound => Failure::refused("curl is missing. Install it, then try again."),
            _ => Failure::during("Cannot start curl")(error),
        })?;

    if output.status.success() {
        return Ok(output.stdout);
    }

    let reason = String::from_utf8_lossy(&output.stderr);

    Err(Failure::refused(format!(
        "Cannot read {address}: {}",
        reason.trim()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_the_fingerprint_that_the_standard_gives_for_abc() {
        assert_eq!(
            fingerprint(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn reads_the_fingerprint_of_one_program() {
        let lines = "aa  orbel-linux-x86_64\nbb  orbel-linux-aarch64\n";

        assert_eq!(
            published(lines, "orbel-linux-aarch64").as_deref(),
            Some("bb")
        );
        assert_eq!(published(lines, "orbel-linux"), None);
    }
}
