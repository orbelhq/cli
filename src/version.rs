use crate::failure::Failure;

const MAJOR: u32 = 4;
/// The newest minor version that this command was tested with.
const NEWEST_MINOR: u32 = 0;

/// Refuses a kernel that this command does not know, from the version that the lock file gives.
pub(crate) fn check(version: &str) -> Result<(), Failure> {
    if is_in_development(version) {
        return Ok(());
    }

    let Some((major, minor)) = numbers(version) else {
        return Err(Failure::refused(format!(
            "The lock file of this project gives Orbel the version \"{version}\", and orbel cannot read it."
        )));
    };

    if major < MAJOR {
        return Err(Failure::refused(format!(
            "This project uses Orbel {version}, older than {MAJOR}.0. Run: orbel upgrade"
        )));
    }

    if (major, minor) > (MAJOR, NEWEST_MINOR) {
        return Err(Failure::refused(format!(
            "This project uses Orbel {version}, newer than your orbel, which knows {MAJOR}.{NEWEST_MINOR}. Run: orbel \
             self-update"
        )));
    }

    Ok(())
}

/// A branch, as Composer writes it: `dev-main` or `4.x-dev`.
fn is_in_development(version: &str) -> bool {
    version.starts_with("dev-") || version.ends_with("-dev")
}

fn numbers(version: &str) -> Option<(u32, u32)> {
    let mut parts = version.trim_start_matches('v').split('.');

    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_versions_it_knows() {
        for version in ["4.0.0", "v4.0.12", "4.0.0-beta1", "4.x-dev", "dev-main"] {
            assert!(check(version).is_ok(), "{version}");
        }
    }

    #[test]
    fn sends_a_newer_project_to_self_update() {
        for version in ["4.1.0", "5.0.0"] {
            assert!(
                check(version)
                    .unwrap_err()
                    .to_string()
                    .ends_with("orbel self-update")
            );
        }
    }

    #[test]
    fn sends_an_older_project_to_upgrade() {
        assert!(
            check("3.7.0")
                .unwrap_err()
                .to_string()
                .ends_with("orbel upgrade")
        );
    }

    #[test]
    fn refuses_a_version_it_cannot_read() {
        assert!(check("four").unwrap_err().to_string().contains("\"four\""));
    }
}
