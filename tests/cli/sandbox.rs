use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs};

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A false `frankenphp`: runs with `sh` the file that it is asked to run with PHP.
const TOOL: &str = "#!/bin/sh\nshift\nexec sh \"$@\"\n";

/// A project in a folder of its own, deleted at the end of the test.
pub(crate) struct Sandbox {
    pub(crate) root: PathBuf,
}

impl Sandbox {
    /// A project that is installed with this version of the kernel, whose program is this script.
    pub(crate) fn with_program(version: &str, script: &str) -> Self {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!("orbel-test-{}-{number}", std::process::id()));
        let sandbox = Self { root };

        sandbox.write(
            "composer.json",
            r#"{"require": {"orbel/php-framework": "^4.0"}}"#,
        );
        sandbox.write(
            "composer.lock",
            &format!(
                r#"{{"packages": [{{"name": "orbel/php-framework", "version": "{version}"}}]}}"#
            ),
        );
        sandbox.write("vendor/orbel/php-framework/bin/console.php", script);
        sandbox.write("src/Orders/Domain/Order.php", "<?php");
        sandbox.write_program("bin/frankenphp", TOOL);

        sandbox
    }

    /// Asks `orbel start`, and waits until the program has noted this many lines in a file.
    pub(crate) fn start(&self, notes: &str, lines: usize) -> Child {
        let start = self.orbel(&["start"]).spawn().unwrap();
        wait_until("the programs start", || {
            self.read(notes).lines().count() == lines
        });

        start
    }

    pub(crate) fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    pub(crate) fn write(&self, name: &str, text: &str) {
        let path = self.path(name);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    pub(crate) fn write_program(&self, name: &str, script: &str) {
        self.write("script", script);
        self.install(&self.path("script"), name);
    }

    /// Another process writes the program. Linux refuses to run a file that this one, or its copy, still holds open.
    pub(crate) fn install(&self, program: &Path, name: &str) {
        let target = self.path(name);

        fs::create_dir_all(target.parent().unwrap()).unwrap();
        run(
            "cp",
            &[&program.to_string_lossy(), &target.to_string_lossy()],
        );
        run("chmod", &["+x", &target.to_string_lossy()]);
    }

    pub(crate) fn read(&self, name: &str) -> String {
        fs::read_to_string(self.path(name)).unwrap_or_default()
    }

    /// `orbel`, in the folder of the project, with the false `frankenphp`.
    pub(crate) fn orbel(&self, words: &[&str]) -> Command {
        let path = format!(
            "{}:{}",
            self.path("bin").display(),
            env::var("PATH").unwrap()
        );
        let mut command = Command::new(env!("CARGO_BIN_EXE_orbel"));
        command
            .args(words)
            .current_dir(&self.root)
            .env("PATH", path);

        command
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

pub(crate) fn run(program: &str, words: &[&str]) -> Output {
    Command::new(program).args(words).output().unwrap()
}

/// Waits for something that another program does, and fails after ten seconds.
pub(crate) fn wait_until(what: &str, is_done: impl Fn() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);

    while !is_done() {
        assert!(Instant::now() < end, "never happened: {what}");
        sleep(Duration::from_millis(20));
    }
}

pub(crate) fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}
