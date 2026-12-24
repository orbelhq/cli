//! The oldest version of a language that the current version of its skeleton accepts.

use crate::language;

pub struct Runtime {
    /// The name of the language, as the user reads it.
    pub name: &'static str,
    /// The command that prints the installed version, and nothing else.
    pub version: &'static [&'static str],
    /// The major and minor numbers of the oldest version.
    pub oldest: (u32, u32),
}

/// Composer does not stop on an old PHP: it creates the project from the last version of the skeleton that accepts it.
pub const PHP: Runtime = Runtime {
    name: "PHP",
    // Without `php.ini`, whose extensions may print warnings.
    version: &["php", "-n", "-r", "echo PHP_VERSION;"],
    oldest: (8, 4),
};

impl Runtime {
    /// The error to show when the installed version is too old. A version that cannot be read is left to the program
    /// that creates the project, which has its own message.
    pub fn too_old(&self) -> Option<String> {
        let output = language::command(self.version, "", "")?.output().ok()?;
        let installed = String::from_utf8(output.stdout).ok()?;
        let installed = installed.trim();
        let (major, minor) = self.oldest;

        (numbers(installed)? < self.oldest).then(|| {
            let name = self.name;

            format!(
                "{name} {installed} is too old: a new project needs {name} {major}.{minor} or later. \
                Update {name}, then run this command again"
            )
        })
    }
}

/// The major and minor numbers of a version.
fn numbers(version: &str) -> Option<(u32, u32)> {
    let mut parts = version.split('.');

    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

#[cfg(test)]
mod tests {
    use super::numbers;

    #[test]
    fn versions_compare_as_numbers() {
        assert!(numbers("8.3.6") < numbers("8.4.0"));
        assert!(numbers("8.10.1") > numbers("8.4.0"));
        assert_eq!(numbers("8.5.0RC1"), Some((8, 5)));
        assert_eq!(numbers("not a version"), None);
    }
}
