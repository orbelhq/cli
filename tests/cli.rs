//! Runs the `orbel` binary in temporary folders, with fake `php` and `composer` programs on Unix.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A new empty folder for one test.
fn folder(test: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("orbel-cli-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();

    path
}

fn orbel(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_orbel"))
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn lists_the_commands_outside_a_project() {
    let output = orbel(&folder("list"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).contains("new <name>"));
}

#[test]
fn lists_the_commands_as_json() {
    let output = orbel(&folder("list-json"), &["list", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    assert!(stdout(&output).starts_with("{\"version\":\"0.3.0\",\"commands\":[{\"name\":\"new <name>\""));
}

#[test]
fn prints_its_version() {
    let output = orbel(&folder("version"), &["--version"]);

    assert_eq!(stdout(&output).trim(), "Orbel CLI 0.3.0");
}

#[test]
fn rejects_a_project_command_outside_a_project() {
    let output = orbel(&folder("unknown"), &["check", "--json"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(stdout(&output).contains("Unknown command \\\"check\\\""));
}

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

#[cfg(unix)]
mod unix {
    use super::{folder, stdout};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output, Stdio};

    fn command(cwd: &Path, args: &[&str], bin: &Path) -> Command {
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
        let mut command = Command::new(env!("CARGO_BIN_EXE_orbel"));
        command.args(args).current_dir(cwd).env("PATH", path);
        command
    }

    fn orbel_with_path(cwd: &Path, args: &[&str], bin: &Path) -> Output {
        command(cwd, args, bin).output().unwrap()
    }

    /// Writes a program from another process. Linux refuses to run a file that is open for writing, and a file that
    /// this process writes stays open in the programs that the other tests are starting.
    fn write_program(script: &str, content: &str, file: &Path) {
        let written = Command::new("sh")
            .args(["-c", script, "sh", content])
            .arg(file)
            .status();

        assert!(written.unwrap().success());
    }

    /// A folder holding one executable shell script named `name`.
    fn fake(test: &str, name: &str, script: &str) -> PathBuf {
        let bin = folder(&format!("{test}-bin"));
        let file = bin.join(name);
        let content = format!("#!/bin/sh\n{script}\n");
        write_program("printf %s \"$1\" > \"$2\" && chmod 755 \"$2\"", &content, &file);

        bin
    }

    fn project(test: &str) -> PathBuf {
        let root = folder(test);
        fs::write(root.join("orbel"), "<?php\n").unwrap();
        fs::create_dir(root.join("src")).unwrap();

        root
    }

    #[test]
    fn forwards_commands_to_the_project_from_a_subfolder() {
        let root = fs::canonicalize(project("forward")).unwrap();
        let bin = fake("forward", "php", "pwd; echo \"$@\"; exit 3");
        let output = orbel_with_path(&root.join("src"), &["check", "--json"], &bin);

        assert_eq!(output.status.code(), Some(3));
        assert_eq!(
            stdout(&output).trim(),
            format!(
                "{}\n{} check --json",
                root.join("src").display(),
                root.join("orbel").display()
            )
        );
    }

    #[test]
    fn the_project_takes_the_place_of_orbel() {
        let bin = fake("exec", "php", "echo $$");
        let child = command(&project("exec"), &["up"], &bin).stdout(Stdio::piped()).spawn();
        let id = child.as_ref().unwrap().id().to_string();

        assert_eq!(stdout(&child.unwrap().wait_with_output().unwrap()).trim(), id);
    }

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

    #[test]
    fn forwards_commands_to_a_go_project() {
        let root = fs::canonicalize(folder("forward-go")).unwrap();
        fs::create_dir_all(root.join("cmd/orbel")).unwrap();
        fs::write(root.join("cmd/orbel/main.go"), "package main\n").unwrap();
        let bin = fake("forward-go", "go", "echo \"$@\"");
        let output = orbel_with_path(&root.join("cmd"), &["routes", "--json"], &bin);

        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            stdout(&output).trim(),
            format!("-C {} run ./cmd/orbel routes --json", root.display())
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
    fn forwards_commands_to_a_node_project() {
        let root = fs::canonicalize(folder("forward-node")).unwrap();
        fs::create_dir(root.join("src")).unwrap();
        fs::write(root.join("src/orbel.ts"), "").unwrap();
        let bin = fake("forward-node", "node", "pwd; echo \"$@\"");
        let output = orbel_with_path(&root.join("src"), &["routes", "--json"], &bin);

        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            stdout(&output).trim(),
            format!(
                "{}\n--env-file-if-exists=.env src/orbel.ts routes --json",
                root.display()
            )
        );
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
    fn forwards_commands_to_a_rust_project() {
        let root = fs::canonicalize(folder("forward-rust")).unwrap();
        fs::create_dir_all(root.join("src/bin")).unwrap();
        fs::write(root.join("src/bin/orbel.rs"), "").unwrap();
        let bin = fake("forward-rust", "cargo", "echo \"$@\"");
        let output = orbel_with_path(&root.join("src"), &["routes", "--json"], &bin);

        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            stdout(&output).trim(),
            format!(
                "run --quiet --manifest-path {}/Cargo.toml --bin orbel -- routes --json",
                root.display()
            )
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

    #[test]
    fn forwards_commands_to_a_kotlin_project_and_not_to_php() {
        let root = fs::canonicalize(folder("forward-kotlin")).unwrap();
        fs::create_dir_all(root.join("src/main/kotlin")).unwrap();
        fs::write(root.join("src/main/kotlin/Main.kt"), "").unwrap();
        fs::write(root.join("orbel"), "").unwrap();
        let bin = fake("forward-kotlin", "sh", "echo \"$@\"");
        let output = orbel_with_path(&root.join("src"), &["routes", "--json"], &bin);

        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            stdout(&output).trim(),
            format!("{}/orbel routes --json", root.display())
        );
    }

    /// A copy of the binary in its own folder, so that `self-update` can replace it.
    fn binary_copy(test: &str) -> PathBuf {
        let copy = folder(test).join("orbel");
        write_program("cp \"$1\" \"$2\"", env!("CARGO_BIN_EXE_orbel"), &copy);

        copy
    }

    /// A fake curl: prints a release tagged `tag`, or writes a script printing "updated" with `-o`.
    fn fake_curl(test: &str, tag: &str) -> PathBuf {
        let script = format!(
            "if [ \"$2\" = -o ]; then printf '#!/bin/sh\\necho updated\\n' > \"$3\"; \\
             else echo '{{\"tag_name\": \"{tag}\"}}'; fi"
        );

        fake(test, "curl", &script)
    }

    fn self_update(binary: &Path, bin: &Path) -> Output {
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());

        Command::new(binary)
            .arg("self-update")
            .env("PATH", path)
            .output()
            .unwrap()
    }

    #[test]
    fn self_update_replaces_the_binary_with_the_latest_release() {
        let binary = binary_copy("update");
        let output = self_update(&binary, &fake_curl("update", "v9.9.9"));

        assert_eq!(output.status.code(), Some(0));
        assert!(stdout(&output).contains("to 9.9.9"));
        assert_eq!(stdout(&Command::new(&binary).output().unwrap()).trim(), "updated");
    }

    #[test]
    fn self_update_keeps_the_binary_when_it_is_the_latest() {
        let binary = binary_copy("up-to-date");
        let tag = format!("v{}", env!("CARGO_PKG_VERSION"));
        let output = self_update(&binary, &fake_curl("up-to-date", &tag));

        assert_eq!(stdout(&output).trim(), "orbel is up to date");
    }
}
