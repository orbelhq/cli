//! `orbel self-update`: replaces this binary with the one of the latest GitHub release.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::output::{quote, Output};
use crate::{FAILURE, SUCCESS, VERSION};

const LATEST: &str = "https://api.github.com/repos/orbelhq/cli/releases/latest";
const DOWNLOAD: &str = "https://github.com/orbelhq/cli/releases/latest/download/";

/// The release asset built for this system, as named by the release workflow.
const ASSET: Option<&str> = match (env::consts::OS.as_bytes(), env::consts::ARCH.as_bytes()) {
    (b"linux", b"x86_64") => Some("orbel-linux-x86_64"),
    (b"linux", b"aarch64") => Some("orbel-linux-aarch64"),
    (b"macos", b"x86_64") => Some("orbel-macos-x86_64"),
    (b"macos", b"aarch64") => Some("orbel-macos-aarch64"),
    (b"windows", b"x86_64") => Some("orbel-windows-x86_64.exe"),
    _ => None,
};

pub fn run(output: &Output) -> u8 {
    let Some(asset) = ASSET else {
        return output.error("No orbel binary is published for this system", FAILURE);
    };

    let Some(latest) = latest_version() else {
        return output.error(
            "Could not read the latest release on GitHub: check your connection",
            FAILURE,
        );
    };

    if latest == VERSION {
        return done(output, false, "orbel is up to date");
    }

    match env::current_exe()
        .map_err(|error| error.to_string())
        .and_then(|exe| replace(&exe, asset))
    {
        Ok(()) => done(output, true, &format!("orbel is updated from {VERSION} to {latest}")),
        Err(error) => output.error(&format!("Could not update orbel: {error}"), FAILURE),
    }
}

fn done(output: &Output, updated: bool, message: &str) -> u8 {
    if output.json {
        println!("{{\"updated\":{updated},\"message\":{}}}", quote(message));
    } else {
        println!("{message}");
    }

    SUCCESS
}

/// The version of the latest release, without the leading `v`.
fn latest_version() -> Option<String> {
    let response = Command::new("curl").args(["-fsSL", LATEST]).output().ok()?;

    if !response.status.success() {
        return None;
    }

    tag_version(&String::from_utf8_lossy(&response.stdout))
}

/// Reads `"tag_name": "v1.2.3"` in the release JSON and returns `1.2.3`.
fn tag_version(release: &str) -> Option<String> {
    let after = &release[release.find("\"tag_name\"")? + "\"tag_name\"".len()..];
    let value = after.trim_start().strip_prefix(':')?.trim_start().strip_prefix('"')?;
    let tag = &value[..value.find('"')?];

    Some(tag.trim_start_matches('v').to_owned())
}

/// Downloads the asset next to the binary, then swaps the two files.
fn replace(exe: &Path, asset: &str) -> Result<(), String> {
    let new = with_suffix(exe, ".new");
    let old = with_suffix(exe, ".old");
    download(&format!("{DOWNLOAD}{asset}"), &new)?;

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        fs::set_permissions(&new, fs::Permissions::from_mode(0o755)).map_err(|error| error.to_string())?;
    }

    // A running binary cannot be overwritten on Windows, but it can be renamed.
    fs::rename(exe, &old)
        .and_then(|()| fs::rename(&new, exe))
        .map_err(|error| error.to_string())?;
    let _ = fs::remove_file(&old);

    Ok(())
}

fn download(url: &str, file: &Path) -> Result<(), String> {
    let downloaded = Command::new("curl")
        .args(["-fsSL", "-o"])
        .arg(file)
        .arg(url)
        .status()
        .is_ok_and(|status| status.success());

    if !downloaded {
        let _ = fs::remove_file(file);

        return Err(format!("the download of {url} failed"));
    }

    Ok(())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);

    PathBuf::from(name)
}

#[cfg(test)]
mod tests {
    use super::tag_version;

    #[test]
    fn reads_the_version_of_the_release_tag() {
        let release = "{\"url\": \"x\", \"tag_name\": \"v0.2.0\", \"name\": \"v0.2.0\"}";

        assert_eq!(tag_version(release).as_deref(), Some("0.2.0"));
    }

    #[test]
    fn finds_no_version_without_a_tag() {
        assert_eq!(tag_version("{\"message\": \"Not Found\"}"), None);
    }
}
