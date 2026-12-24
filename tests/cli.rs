//! The commands of `orbel`, but `orbel new`, which `new.rs` tests.

#![allow(clippy::unwrap_used)]

mod common;

use common::{folder, orbel, stdout};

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
    assert!(stdout(&output).starts_with("{\"version\":\"0.5.0\",\"commands\":[{\"name\":\"new <name>\""));
}

#[test]
fn prints_its_version() {
    let output = orbel(&folder("version"), &["--version"]);

    assert_eq!(stdout(&output).trim(), "Orbel CLI 0.5.0");
}

#[test]
fn rejects_a_project_command_outside_a_project() {
    let output = orbel(&folder("unknown"), &["check", "--json"]);

    assert_eq!(output.status.code(), Some(2));
    assert!(stdout(&output).contains("Unknown command \\\"check\\\""));
}

#[cfg(unix)]
mod unix {
    use super::common::unix::{command, fake, orbel_with_path, write_program};
    use super::{folder, stdout};
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output, Stdio};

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
