//! Runs the `orbel` binary in temporary folders, with fake programs on Unix.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A new empty folder for one test.
pub fn folder(test: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("orbel-cli-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).unwrap();

    path
}

pub fn orbel(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_orbel"))
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap()
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[cfg(unix)]
pub mod unix {
    use super::folder;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Output};

    pub fn command(cwd: &Path, args: &[&str], bin: &Path) -> Command {
        let path = format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default());
        let mut command = Command::new(env!("CARGO_BIN_EXE_orbel"));
        command.args(args).current_dir(cwd).env("PATH", path);
        command
    }

    pub fn orbel_with_path(cwd: &Path, args: &[&str], bin: &Path) -> Output {
        command(cwd, args, bin).output().unwrap()
    }

    /// Writes a program from another process. Linux refuses to run a file that is open for writing, and a file that
    /// this process writes stays open in the programs that the other tests are starting.
    pub fn write_program(script: &str, content: &str, file: &Path) {
        let written = Command::new("sh")
            .args(["-c", script, "sh", content])
            .arg(file)
            .status();

        assert!(written.unwrap().success());
    }

    /// A folder holding one executable shell script named `name`.
    pub fn fake(test: &str, name: &str, script: &str) -> PathBuf {
        let bin = folder(&format!("{test}-bin"));
        let file = bin.join(name);
        let content = format!("#!/bin/sh\n{script}\n");
        write_program("printf %s \"$1\" > \"$2\" && chmod 755 \"$2\"", &content, &file);

        bin
    }
}
