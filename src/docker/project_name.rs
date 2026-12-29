use std::path::Path;

use crate::failure::Failure;
use crate::random::random_number;

/// Docker keeps the data of two projects together when they have the same name.
pub(super) fn unique_name(root: &Path) -> Result<String, Failure> {
    let folder = root.file_name().unwrap_or_default().to_string_lossy();
    let number = random_number().map_err(Failure::during("Cannot name the project"))?;

    Ok(format!("{}-{:04x}", readable(&folder), number % 0x1_0000))
}

/// The characters that Docker accepts in a name.
fn readable(folder: &str) -> String {
    let name: String = folder
        .to_lowercase()
        .chars()
        .filter(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_'))
        .collect();
    let name = name.trim_matches(['-', '_']);

    if name.is_empty() { "orbel" } else { name }.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn docker_accepts_the_name_of_every_folder() {
        let names = [
            ("Shop", "shop"),
            ("_My shop!", "myshop"),
            ("été", "t"),
            ("!!", "orbel"),
            ("", "orbel"),
        ];

        for (folder, name) in names {
            assert_eq!(readable(folder), name);
        }
    }
}
