//! `orbel new`, with fake `composer`, `git`, `npm`... on Unix.

#![allow(clippy::unwrap_used)]

mod common;

use std::fs;

use common::{folder, orbel, stdout};

#[test]
fn new_needs_a_valid_folder_name() {
    let cwd = folder("new-name");

    assert_eq!(orbel(&cwd, &["new"]).status.code(), Some(2));
    assert_eq!(orbel(&cwd, &["new", "../api"]).status.code(), Some(2));
    assert_eq!(orbel(&cwd, &["new", "-h"]).status.code(), Some(2));
}

#[test]
fn new_refuses_an_existing_folder() {
    let cwd = folder("new-exists");
    fs::create_dir(cwd.join("my-api")).unwrap();

    assert_eq!(orbel(&cwd, &["new", "my-api"]).status.code(), Some(1));
}

#[test]
fn new_rejects_an_unknown_language() {
    let output = orbel(&folder("new-lang"), &["new", "my-api", "--lang=cobol", "--json"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(stdout(&output).contains("Unknown language cobol: use one of kotlin, php, go, node, rust"));
}

#[test]
fn new_rejects_an_unknown_example_or_database() {
    let cwd = folder("new-options");
    let example = orbel(&cwd, &["new", "my-api", "--example=big", "--json"]);
    let database = orbel(&cwd, &["new", "my-api", "--db=oracle", "--json"]);

    assert_eq!((example.status.code(), database.status.code()), (Some(2), Some(2)));
    assert!(stdout(&example).contains("Unknown example big: use one of flat, layered"));
    assert!(stdout(&database).contains("Unknown database oracle: use one of sqlite, postgres, mysql"));
}

#[cfg(unix)]
mod unix {
    use super::common::unix::{fake, orbel_with_path};
    use super::{folder, stdout};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::Output;

    #[test]
    fn new_prints_one_json_object() {
        let bin = fake("new-json", "composer", "echo Installing; mkdir \"$3\"");
        let output = orbel_with_path(&folder("new-json"), &["new", "my-api", "--json"], &bin);

        let created = "{\"created\":\"my-api\",\"language\":\"php\",\"start\":\"orbel up\"}\n";
        assert_eq!(stdout(&output), created);
        assert!(output.stderr.starts_with(b"Installing"));
    }

    #[test]
    fn new_creates_the_project_with_composer() {
        let cwd = folder("new");
        let bin = fake("new", "composer", "echo \"$@\" > ../composer-args; mkdir \"$3\"");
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
    fn new_clones_a_go_project_without_its_history_or_its_examples() {
        let cwd = folder("new-go");
        let script = "echo \"$@\" > ../git-args; mkdir -p \"$6\"; cd \"$6\"; \
            mkdir -p .git examples/flat cmd/orbel; echo PORT=8000 > .env.example";
        let bin = fake("new-go", "git", script);
        let output = orbel_with_path(&cwd, &["new", "my-api", "--lang=go"], &bin);
        let project = cwd.join("my-api");

        assert_eq!(output.status.code(), Some(0));
        assert!(stdout(&output).contains("cd my-api && orbel serve"));
        assert!(!project.join(".git").exists());
        assert!(!project.join("examples").exists());
        assert_eq!(fs::read_to_string(project.join(".env")).unwrap().trim(), "PORT=8000");
        assert_eq!(
            fs::read_to_string(cwd.parent().unwrap().join("git-args"))
                .unwrap()
                .trim(),
            "clone --quiet --depth 1 https://github.com/orbelhq/go my-api"
        );
    }

    /// A project of `orbelhq/node` created with fake `git` and `npm`; `npm` ends with this code.
    fn new_node_project(test: &str, npm_code: u8) -> (PathBuf, Output) {
        let cwd = folder(test);
        let clone = "[ \"$1\" = clone ] && mkdir -p \"$6/.git/old\"; [ \"$1\" = init ] && mkdir .git; exit 0";
        let git = fake(&format!("{test}-git"), "git", clone);
        let npm = fake(test, "npm", &format!("ls -A; echo \"npm $@\"; exit {npm_code}"));
        let path = PathBuf::from(format!("{}:{}", git.display(), npm.display()));
        let output = orbel_with_path(&cwd, &["new", "my-api", "--lang=node"], &path);

        (cwd.join("my-api"), output)
    }

    #[test]
    fn new_installs_a_node_project_in_a_new_git_repository() {
        let (project, output) = new_node_project("new-node", 0);

        assert_eq!(output.status.code(), Some(0));
        assert!(output.stderr.starts_with(b".git\nnpm install\n"));
        assert!(stdout(&output).contains("cd my-api && orbel serve"));
        assert!(project.join(".git").is_dir());
        assert!(!project.join(".git/old").exists());
    }

    #[test]
    fn new_says_which_step_of_the_setup_failed() {
        let (_, output) = new_node_project("new-node-fails", 1);

        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stderr).contains("The project is created, but npm install failed"));
    }

    #[test]
    fn new_clones_a_rust_project() {
        let cwd = folder("new-rust");
        let bin = fake(
            "new-rust",
            "git",
            "echo \"$@\" > ../rust-args; mkdir -p \"$6/examples/flat\"",
        );
        let output = orbel_with_path(&cwd, &["new", "my-api", "--lang=rust"], &bin);

        assert_eq!(output.status.code(), Some(0));
        assert!(stdout(&output).contains("cd my-api && orbel serve"));
        assert!(!cwd.join("my-api/examples").exists());
        assert_eq!(
            fs::read_to_string(cwd.parent().unwrap().join("rust-args"))
                .unwrap()
                .trim(),
            "clone --quiet --depth 1 https://github.com/orbelhq/rust my-api"
        );
    }

    #[test]
    fn new_clones_a_kotlin_project() {
        let cwd = folder("new-kotlin");
        let bin = fake(
            "new-kotlin",
            "git",
            "echo \"$@\" > ../kotlin-args; mkdir -p \"$6/examples/flat\"",
        );
        let output = orbel_with_path(&cwd, &["new", "my-api", "--lang=kotlin"], &bin);

        assert_eq!(output.status.code(), Some(0));
        assert!(stdout(&output).contains("cd my-api && orbel serve"));
        assert!(!cwd.join("my-api/examples").exists());
        assert_eq!(
            fs::read_to_string(cwd.parent().unwrap().join("kotlin-args"))
                .unwrap()
                .trim(),
            "clone --quiet --depth 1 https://github.com/orbelhq/kotlin my-api"
        );
    }

    /// Clones a skeleton with what only its repository uses, a migration in each example, and a driver in a comment.
    const CLONE: &str = r#"[ "$1" = clone ] || exit 0
        mkdir -p "$6" && cd "$6" && mkdir -p .git .github/workflows scripts src
        touch .github/workflows/ci.yml .github/workflows/parity.yml scripts/examples.sh
        printf '# Rules\n\n## Parity\n\nA table.\n\n## Code\n' > AGENTS.md
        echo DATABASE_URL=sqlite:storage/database.sqlite > .env.example
        echo '    // runtimeOnly("org.postgresql:postgresql:1")' > build.gradle.kts
        for example in flat layered; do
            mkdir -p "examples/$example/src/domain" "examples/$example/database/migrations"
            echo "$example" > "examples/$example/src/domain/form"
            echo 'id INTEGER PRIMARY KEY AUTOINCREMENT' > "examples/$example/database/migrations/1.sql"
        done"#;

    /// A project created with the fake `git` above and another fake program, which writes its arguments.
    fn new_project(test: &str, program: &str, script: &str, options: &[&str]) -> (PathBuf, Output) {
        let cwd = folder(test);
        let git = fake(&format!("{test}-git"), "git", CLONE);
        let other = fake(test, program, script);
        let path = PathBuf::from(format!("{}:{}", git.display(), other.display()));
        let output = orbel_with_path(&cwd, &[&["new", "my-api"], options].concat(), &path);

        (cwd.join("my-api"), output)
    }

    fn read(project: &Path, file: &str) -> String {
        fs::read_to_string(project.join(file)).unwrap().trim().to_owned()
    }

    #[test]
    fn new_leaves_out_what_only_the_skeleton_uses() {
        let (project, output) = new_project("new-clean", "go", "", &["--lang=go"]);

        assert_eq!(output.status.code(), Some(0));
        assert_eq!(read(&project, "AGENTS.md"), "# Rules\n\n## Code");
        assert!(project.join(".github/workflows/ci.yml").is_file());

        for path in [".github/workflows/parity.yml", "scripts", "examples", "src/domain"] {
            assert!(!project.join(path).exists(), "{path}");
        }
    }

    #[test]
    fn new_lays_an_example_over_a_clone() {
        let options = ["--lang=rust", "--example=layered"];
        let (project, output) = new_project("new-example", "cargo", "echo \"cargo $@\"", &options);

        assert_eq!(output.status.code(), Some(0));
        assert_eq!(read(&project, "src/domain/form"), "layered");
        assert!(!project.join("examples").exists());
        assert!(output.stderr.starts_with(b"cargo add --quiet uuid thiserror"));
    }

    #[test]
    fn new_takes_the_example_of_a_php_project_from_its_repository() {
        let script = "mkdir \"$3\"; echo local > \"$3/README.md\"";
        let (project, output) = new_project("new-php-example", "composer", script, &["--example=flat"]);
        let mut files: Vec<_> = fs::read_dir(&project)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        files.sort();

        assert_eq!(output.status.code(), Some(0));
        assert_eq!(read(&project, "src/domain/form"), "flat");
        assert_eq!(files, ["README.md", "database", "src"]);
    }

    #[test]
    fn new_sets_the_database_of_the_code_and_of_the_example() {
        let options = ["--lang=kotlin", "--example=flat", "--db=postgres"];
        let (project, output) = new_project("new-db", "gradle", "", &options);
        let url = "DATABASE_URL=postgres://user:password@localhost:5432/app";

        assert_eq!(output.status.code(), Some(0));
        assert!(stdout(&output).contains("write the address of your database in .env"));
        assert_eq!(
            (read(&project, ".env"), read(&project, ".env.example")),
            (url.into(), url.into())
        );
        assert_eq!(
            read(&project, "build.gradle.kts"),
            "runtimeOnly(\"org.postgresql:postgresql:1\")"
        );
        assert_eq!(
            read(&project, "database/migrations/1.sql"),
            "id BIGINT GENERATED ALWAYS AS IDENTITY PRIMARY KEY"
        );
    }

    #[test]
    fn new_says_what_to_do_when_the_skeleton_has_another_driver() {
        let options = ["--lang=kotlin", "--db=mysql"];
        let (_, output) = new_project("new-db-fails", "gradle", "", &options);

        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stderr).contains("set the database as README.md says"));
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
