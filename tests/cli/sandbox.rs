use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs};

/// What `check` says of a correct project.
pub(crate) const CORRECT: &str =
    "formatting: OK\nlayers: OK\nPHPStan: OK\ntests: OK\nknown vulnerabilities: none\n";

static NEXT_NUMBER: AtomicU32 = AtomicU32::new(0);

/// A fake `frankenphp`, which runs the PHP file with `sh`, and gives it the setting of `-d`.
const FAKE_FRANKENPHP: &str = r#"#!/bin/sh
shift
case "$1" in
    -d?*) export PHP_SETTING="${1#-d}"; shift ;;
esac
exec sh "$@"
"#;

/// A fake `composer`, which knows no vulnerability.
const FAKE_COMPOSER: &str = r#"#!/bin/sh
echo '{"advisories": []}'
"#;

/// A fake `php-cs-fixer`, which finds nothing to correct.
const FAKE_PHP_CS_FIXER: &str = r#"echo '{"files": []}'"#;

pub(crate) struct Sandbox {
    pub(crate) root: PathBuf,
}

impl Sandbox {
    pub(crate) fn with_program(version: &str, script: &str) -> Self {
        let number = NEXT_NUMBER.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!("orbel-test-{}-{number}", std::process::id()));
        let sandbox = Self { root };

        sandbox.write(
            "composer.json",
            r#"{"require": {"orbel/framework": "^4.0"}}"#,
        );
        sandbox.write(
            "composer.lock",
            &format!(r#"{{"packages": [{{"name": "orbel/framework", "version": "{version}"}}]}}"#),
        );
        sandbox.write("vendor/orbel/framework/bin/console.php", script);
        sandbox.write("src/Orders/Domain/Order.php", "<?php");
        sandbox.write_program("vendor/bin/frankenphp", FAKE_FRANKENPHP);
        sandbox.write_program("vendor/bin/composer", FAKE_COMPOSER);
        sandbox.write("vendor/bin/php-cs-fixer", FAKE_PHP_CS_FIXER);
        sandbox.write(".php-cs-fixer.php", "<?php");
        sandbox.write("vendor/bin/phpstan", "");
        sandbox.write("phpstan.neon", "");
        sandbox.write("vendor/bin/phpunit", "");
        sandbox.write("phpunit.xml", "");

        sandbox
    }

    pub(crate) fn start(&self, file: &str, lines: usize) -> Child {
        let start = self.orbel(&["start"]).spawn().unwrap();
        wait_until("the programs start", || {
            self.read(file).lines().count() == lines
        });

        start
    }

    /// What the command says when it cannot start.
    pub(crate) fn failed_start(&self) -> String {
        let output = self.orbel(&["start"]).output().unwrap();
        assert_eq!(output.status.code(), Some(1));

        text(&output.stderr)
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

    /// Linux refuses to run a file that this process still holds open, so `cp` writes it.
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

    pub(crate) fn migrations(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.path("migrations"))
            .into_iter()
            .flatten()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();

        names
    }

    /// On macOS, `script` has other options, and writes `^D` when its input ends.
    pub(crate) fn screen_of_orbel(&self, command: &str) -> String {
        self.screen_after_typing("", command)
    }

    pub(crate) fn screen_after_typing(&self, keys: &str, command: &str) -> String {
        let program = env!("CARGO_BIN_EXE_orbel");
        let line = format!("{program} {command}");
        let arguments = if cfg!(target_os = "macos") {
            [
                &["-q", "/dev/null", program],
                &*command.split(' ').collect::<Vec<_>>(),
            ]
            .concat()
        } else {
            vec!["-q", "-e", "-c", &line]
        };
        let mut script = self
            .in_the_project("script", &arguments)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut keyboard = script.stdin.take().unwrap();
        keyboard.write_all(keys.as_bytes()).unwrap();

        text(&script.wait_with_output().unwrap().stdout)
    }

    /// The exit code, then what the command says.
    pub(crate) fn answer(&self, arguments: &[&str]) -> (i32, String) {
        let output = self
            .orbel(arguments)
            .env_remove("REDIS_URL")
            .env_remove("MEMCACHED_URL")
            .output()
            .unwrap();

        (
            output.status.code().unwrap(),
            text(&output.stdout) + &text(&output.stderr),
        )
    }

    pub(crate) fn orbel(&self, arguments: &[&str]) -> Command {
        self.in_the_project(env!("CARGO_BIN_EXE_orbel"), arguments)
    }

    pub(crate) fn in_the_project(&self, program: &str, arguments: &[&str]) -> Command {
        let path = format!(
            "{}:{}",
            self.path("vendor/bin").display(),
            env::var("PATH").unwrap()
        );
        let mut command = Command::new(program);
        command
            .args(arguments)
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

/// The refusal alone, or everything that `check` accepted.
pub(crate) fn refusal_or_answer(check: &mut Command) -> (Option<i32>, String) {
    let output = check.output().unwrap();
    let answer = if output.status.success() {
        output.stdout
    } else {
        output.stderr
    };

    (output.status.code(), text(&answer))
}

pub(crate) fn run(program: &str, arguments: &[&str]) -> Output {
    Command::new(program).args(arguments).output().unwrap()
}

pub(crate) fn stop(mut start: Child) {
    run("kill", &["-TERM", &start.id().to_string()]);

    assert!(start.wait().unwrap().success());
}

pub(crate) fn end_with(signal: &str, command: Child) -> Output {
    run("kill", &[signal, &command.id().to_string()]);

    command.wait_with_output().unwrap()
}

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
