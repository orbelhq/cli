use std::env::consts::{ARCH, OS};
use std::io::ErrorKind;
use std::process::Command;

use semver::Version;

use crate::failure::Failure;
use crate::folder::file::checksum;

const RELEASES_URL: &str = "https://github.com/orbelhq/cli/releases";
const CHECKSUMS_FILE: &str = "SHA256SUMS";

pub(crate) struct Release {
    pub(crate) version: Version,
}

impl Release {
    /// GitHub answers with the page of the latest version, trial versions left out.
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

        page.strip_prefix(&format!("{RELEASES_URL}/tag/v"))
            .and_then(|version| Version::parse(version.trim()).ok())
            .map(|version| Self { version })
            .ok_or_else(|| {
                Failure::refused(format!(
                    "There is no published version of orbel at {RELEASES_URL}."
                ))
            })
    }

    pub(crate) fn download_program(&self) -> Result<Vec<u8>, Failure> {
        let name = format!("orbel-{OS}-{ARCH}");
        let checksums = self.download(CHECKSUMS_FILE)?;
        let expected =
            published_checksum(&String::from_utf8_lossy(&checksums), &name).ok_or_else(|| {
                Failure::refused(format!("orbel {} has no program {name}.", self.version))
            })?;
        let program = self.download(&name)?;

        if checksum(&program) != expected {
            return Err(Failure::refused(format!(
                "The file {name} that was received is not the one that was published. Nothing was \
                 installed. Try again."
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

/// Each line is `<checksum>  <name>`, as `sha256sum` writes it.
fn published_checksum(lines: &str, name: &str) -> Option<String> {
    lines
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find(|(_, found)| *found == name)
        .map(|(checksum, _)| checksum.to_owned())
}

fn curl(options: &[&str], path: &str) -> Result<Vec<u8>, Failure> {
    let url = format!("{RELEASES_URL}/{path}");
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
        .arg(&url)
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
        "Cannot read {url}: {}",
        reason.trim()
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_checksum_of_one_program() {
        let lines = "aa  orbel-linux-x86_64\nbb  orbel-linux-aarch64\n";

        assert_eq!(
            published_checksum(lines, "orbel-linux-aarch64").as_deref(),
            Some("bb")
        );
        assert_eq!(published_checksum(lines, "orbel-linux"), None);
    }
}
