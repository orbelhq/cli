//! `orbel new <name>`: creates a project from the `orbel/php` skeleton with Composer.

use std::path::Path;
use std::process::Command;

use crate::output::Output;
use crate::{FAILURE, SUCCESS, USAGE};

const SKELETON: &str = "orbel/php";

/// Composer is a batch file on Windows.
const COMPOSER: &str = if cfg!(windows) { "composer.bat" } else { "composer" };

pub fn run(args: &[String], output: &Output) -> u8 {
    let Some(name) = args.iter().find(|arg| !arg.starts_with("--")) else {
        return output.error("Give a folder name: orbel new my-api", USAGE);
    };

    if !is_valid_name(name) {
        return output.error(
            "Use letters, digits, '.', '_' or '-' for the folder name: orbel new my-api",
            USAGE,
        );
    }

    if Path::new(name).exists() {
        return output.error(&format!("The folder {name} already exists"), FAILURE);
    }

    if !succeeds(COMPOSER, &["create-project", SKELETON, name], ".") {
        return output.error(
            "Composer could not create the project: install Composer, or read its message above",
            FAILURE,
        );
    }

    if args.iter().any(|arg| arg == "--git") && !start_git(name) {
        return output.error(
            "The project is ready, but Git could not create its first commit",
            FAILURE,
        );
    }

    if !output.json {
        println!("\nYour API is ready: cd {name} && orbel up");
    }

    SUCCESS
}

fn is_valid_name(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('.')
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-'))
}

fn start_git(folder: &str) -> bool {
    succeeds("git", &["init", "--quiet"], folder)
        && succeeds("git", &["add", "--all"], folder)
        && succeeds(
            "git",
            &["commit", "--quiet", "--message", "chore: create the project"],
            folder,
        )
}

fn succeeds(program: &str, args: &[&str], folder: &str) -> bool {
    Command::new(program)
        .args(args)
        .current_dir(folder)
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(test)]
mod tests {
    use super::is_valid_name;

    #[test]
    fn accepts_simple_folder_names() {
        assert!(is_valid_name("my-api"));
        assert!(is_valid_name("shop_v2.api"));
    }

    #[test]
    fn rejects_paths_and_hidden_folders() {
        assert!(!is_valid_name("../api"));
        assert!(!is_valid_name("my api"));
        assert!(!is_valid_name(".api"));
        assert!(!is_valid_name(""));
    }
}
