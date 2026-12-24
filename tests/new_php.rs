//! `orbel new` for a PHP project, with fake `composer` and `php` on Unix.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;

use common::{folder, orbel, stdout};

#[test]
fn new_refuses_an_existing_folder() {
    let cwd = folder("new-exists");
    fs::create_dir(cwd.join("my-api")).unwrap();
    let output = orbel(&cwd, &["new", "my-api", "--json"]);

    assert_eq!(output.status.code(), Some(1));
    assert!(stdout(&output).contains("The folder my-api already exists"));
}

#[cfg(unix)]
mod unix {
    use super::common::unix::{fake, orbel_with_path};
    use super::{folder, stdout};
    use std::fs;
    use std::path::{Path, PathBuf};

    /// Fake `composer` and `php`, whatever PHP the machine has.
    fn fake_php(test: &str, version: &str, composer: &str) -> PathBuf {
        let php = fake(&format!("{test}-php"), "php", &format!("printf {version}"));
        let composer = fake(test, "composer", composer);

        PathBuf::from(format!("{}:{}", php.display(), composer.display()))
    }

    #[test]
    fn new_refuses_a_php_too_old_for_the_skeleton() {
        let cwd = folder("new-old-php");
        let bin = fake_php("new-old-php", "8.3.6", "mkdir \"$3\"");
        let output = orbel_with_path(&cwd, &["new", "my-api", "--json"], &bin);

        let error =
            "PHP 8.3.6 is too old: a new project needs PHP 8.4 or later. Update PHP, then run this command again";
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(stdout(&output), format!("{{\"error\":\"{error}\"}}\n"));
        assert!(!cwd.join("my-api").exists());
    }

    #[test]
    fn new_prints_one_json_object() {
        let bin = fake_php("new-json", "8.4.0", "echo Installing; mkdir \"$3\"");
        let output = orbel_with_path(&folder("new-json"), &["new", "my-api", "--json"], &bin);

        let created = "{\"created\":\"my-api\",\"language\":\"php\",\"start\":\"orbel up\"}\n";
        assert_eq!(stdout(&output), created);
        assert!(output.stderr.starts_with(b"Installing"));
    }

    #[test]
    fn new_creates_the_project_with_composer() {
        let cwd = folder("new");
        let bin = fake_php("new", "8.5.1", "echo \"$@\" > ../composer-args; mkdir \"$3\"");
        let output = orbel_with_path(&cwd, &["new", "my-api"], &bin);

        assert_eq!(output.status.code(), Some(0));
        assert!(stdout(&output).contains("cd my-api && orbel up"));
        assert!(Path::new(&cwd.join("my-api")).is_dir());
        assert_eq!(
            fs::read_to_string(cwd.parent().unwrap().join("composer-args"))
                .unwrap()
                .trim(),
            "create-project orbel/php my-api"
        );
    }

    #[test]
    fn new_adds_the_server_of_a_php_project_with_capsule() {
        let composer = fake(
            "new-php-db-composer",
            "composer",
            "echo \"composer $@\"; [ \"$1\" = require ] || mkdir \"$3\"",
        );
        let php = fake("new-php-db", "php", "echo \"php $@\"");
        let path = PathBuf::from(format!("{}:{}", composer.display(), php.display()));
        let output = orbel_with_path(&folder("new-php-db"), &["new", "my-api", "--db=postgres"], &path);

        assert_eq!(output.status.code(), Some(0));
        assert!(!stdout(&output).contains("DATABASE_URL"));
        assert!(String::from_utf8_lossy(&output.stderr)
            .ends_with("composer require --dev orbel/capsule\nphp orbel capsule install --with=postgres\n"));
    }
}
