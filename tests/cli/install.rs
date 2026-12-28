use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use crate::sandbox::{Sandbox, run, text};

/// A false `curl`: reads the files of the folder `published`, and sends the latest page to the one of its version.
const CURL: &str = r#"#!/bin/sh
for address; do :; done
while [ $# -gt 1 ]; do
    [ "$1" = --output ] && output=$2
    shift
done
case "$address" in
    */latest) printf 'https://github.com/orbelhq/cli/releases/tag/v%s' "$(cat published/version)"; exit ;;
esac
file=published/$(basename "$address")
echo "$address" >> published/asked
[ -f "$file" ] || { echo 'not found' >&2; exit 22; }
cat "$file" > "${output:-/dev/stdout}"
"#;

const NEW: &str = "#!/bin/sh\necho the new orbel\n";

/// A machine where a version is published, and where orbel is installed in `bin`.
struct Machine {
    sandbox: Sandbox,
}

impl Machine {
    fn with_published(version: &str, content: &str) -> Self {
        let sandbox = Sandbox::with_program("4.0.0", "exit 0");
        let name = published_name();
        sandbox.write_program("bin/curl", CURL);
        sandbox.write("published/version", version);
        sandbox.write(&format!("published/{name}"), content);
        let sums = Command::new("sh")
            .args([
                "-c",
                "command -v sha256sum > /dev/null && sha256sum \"$0\" || shasum -a 256 \"$0\"",
                &name,
            ])
            .current_dir(sandbox.path("published"))
            .output()
            .unwrap();
        sandbox.write("published/SHA256SUMS", &text(&sums.stdout));
        sandbox.install(Path::new(env!("CARGO_BIN_EXE_orbel")), "bin/orbel");

        Self { sandbox }
    }

    /// The published program changes after its fingerprint was written.
    fn spoil(&self) {
        self.sandbox
            .write(&format!("published/{}", published_name()), "something else");
    }

    fn command(&self, program: PathBuf, word: &str) -> Command {
        let mut command = Command::new(program);
        let path = format!(
            "{}:{}",
            self.sandbox.path("bin").display(),
            std::env::var("PATH").unwrap()
        );
        command
            .arg(word)
            .current_dir(&self.sandbox.root)
            .env("PATH", path);

        command
    }

    fn update(&self) -> Output {
        self.command(self.sandbox.path("bin/orbel"), "self-update")
            .output()
            .unwrap()
    }

    fn installer(&self) -> Command {
        let script = concat!(env!("CARGO_MANIFEST_DIR"), "/install.sh");
        let mut command = self.command("sh".into(), script);
        command.env("ORBEL_INSTALL_DIR", self.sandbox.path("installed"));

        command
    }

    fn files_in(&self, folder: &str) -> usize {
        fs::read_dir(self.sandbox.path(folder)).unwrap().count()
    }
}

fn published_name() -> String {
    format!("orbel-{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

#[test]
fn self_update_installs_a_newer_version() {
    let machine = Machine::with_published("99.0.0", NEW);

    let output = machine.update();

    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(text(&output.stdout).starts_with("orbel 99.0.0 replaces "));
    assert_eq!(text(&machine.update().stdout), "the new orbel\n");
}

#[test]
fn self_update_refuses_a_file_that_is_not_the_published_one() {
    let machine = Machine::with_published("99.0.0", NEW);
    let before = fs::read(machine.sandbox.path("bin/orbel")).unwrap();
    let files = machine.files_in("bin");
    machine.spoil();

    let output = machine.update();

    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("Nothing was installed"));
    assert!(fs::read(machine.sandbox.path("bin/orbel")).unwrap() == before);
    assert_eq!(machine.files_in("bin"), files);
}

#[test]
fn self_update_never_goes_back() {
    let machine = Machine::with_published("0.5.1", NEW);

    let output = machine.update();

    assert!(output.status.success());
    assert!(text(&output.stdout).contains("is the latest version"));
    assert!(!machine.sandbox.path("published/asked").exists());
}

#[test]
fn self_update_leaves_homebrew_alone() {
    let machine = Machine::with_published("99.0.0", NEW);
    let place = "Cellar/orbel/1.0.0/bin/orbel";
    machine
        .sandbox
        .install(Path::new(env!("CARGO_BIN_EXE_orbel")), place);

    let output = machine
        .command(machine.sandbox.path(place), "self-update")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(1));
    assert!(text(&output.stderr).contains("brew upgrade orbel"));
}

#[test]
fn the_script_installs_the_published_program() {
    let machine = Machine::with_published("1.0.0", NEW);

    let output = machine.installer().output().unwrap();

    assert!(output.status.success(), "{}", text(&output.stderr));
    let installed = machine.sandbox.path("installed/orbel");
    assert_eq!(
        text(&run(&installed.to_string_lossy(), &[]).stdout),
        "the new orbel\n"
    );
    assert_eq!(machine.files_in("installed"), 1);
}

#[test]
fn the_script_goes_back_to_a_chosen_version() {
    let machine = Machine::with_published("1.0.0", NEW);

    assert!(
        machine
            .installer()
            .env("ORBEL_VERSION", "0.9.0")
            .status()
            .unwrap()
            .success()
    );

    assert!(
        machine
            .sandbox
            .read("published/asked")
            .contains("/download/v0.9.0/SHA256SUMS")
    );
}

#[test]
fn the_script_installs_nothing_without_the_right_fingerprint() {
    let spoiled = Machine::with_published("1.0.0", NEW);
    spoiled.spoil();
    let bare = Machine::with_published("1.0.0", NEW);
    fs::remove_file(bare.sandbox.path("published/SHA256SUMS")).unwrap();
    let unknown = Machine::with_published("1.0.0", NEW);
    unknown
        .sandbox
        .write("published/SHA256SUMS", "aa  orbel-other\n");

    for machine in [spoiled, bare, unknown] {
        let output = machine.installer().output().unwrap();

        assert_eq!(output.status.code(), Some(1));
        assert!(text(&output.stderr).contains("Nothing was installed"));
        assert_eq!(machine.files_in("installed"), 0);
    }
}
