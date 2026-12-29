use std::io::{self, ErrorKind, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::compose_file::ComposeFile;
use crate::failure::Failure;
use crate::settings::Settings;

/// Docker reads `.env` by itself, and shows its secrets when a line is wrong.
const COMPOSE: &str = "docker compose --ansi never --env-file /dev/null --file";
const TIMEOUT: Duration = Duration::from_secs(30);
const POLL_INTERVAL: Duration = Duration::from_millis(20);

pub(crate) fn command(root: &Path, arguments: &[&str]) -> Result<Command, Failure> {
    let mut command = Command::new("docker");
    command
        .args(COMPOSE.split(' ').skip(1))
        .arg("compose.yaml")
        .args(arguments);
    prepare(&mut command, root)?;

    Ok(command)
}

/// The services stop even when `up` was cut before it could stop them, and even when the file
/// has lost one of them since.
pub(crate) fn up_command(root: &Path, names: &[&str]) -> Result<Command, Failure> {
    let mut command = Command::new("sh");
    command
        .arg("-c")
        .arg(format!(
            "umask 077; exec > \"$0\" 2>&1; trap : TERM\n\
             file=$(cat compose.yaml)\n\
             {COMPOSE} compose.yaml up --abort-on-container-exit \"$@\"\n\
             printf '%s\\n' \"$file\" | {COMPOSE} - stop \"$@\""
        ))
        .arg(super::LOG_FILE)
        .args(names);
    prepare(&mut command, root)?;

    Ok(command)
}

fn prepare(command: &mut Command, root: &Path) -> Result<(), Failure> {
    let settings = Settings::read(root)?;
    let is_for_compose = |name: &str| name.starts_with("COMPOSE_") || name.starts_with("DOCKER_");
    command
        .envs(
            settings
                .missing_from_the_environment()
                .filter(|(name, _)| !is_for_compose(name)),
        )
        .env_remove("COMPOSE_PROJECT_NAME")
        .current_dir(root);

    Ok(())
}

/// In its own group, so that Ctrl+C does not cut its answer.
pub(super) fn run(root: &Path, arguments: &[&str]) -> Result<String, Failure> {
    run_in_group(root, 0, arguments)
}

/// Whoever stops the group also stops this command, when Docker does not answer.
pub(crate) fn run_in_group(
    root: &Path,
    group_id: i32,
    arguments: &[&str],
) -> Result<String, Failure> {
    let mut command = command(root, arguments)?;
    command.process_group(group_id).stdin(Stdio::null());

    answer(spawn(&mut command)?)
}

/// Runs on a file that is not the one of the project, or no longer.
pub(super) fn run_on(
    root: &Path,
    file: &ComposeFile,
    arguments: &[&str],
) -> Result<String, Failure> {
    let mut command = Command::new("docker");
    command
        .args(COMPOSE.split(' ').skip(1))
        .arg("-")
        .args(arguments);
    prepare(&mut command, root)?;
    let mut child = spawn(command.process_group(0).stdin(Stdio::piped()))?;

    // When Docker leaves before it reads all, its answer says why.
    let written = child
        .stdin
        .take()
        .map_or(Ok(()), |mut input| input.write_all(file.text.as_bytes()));
    let answer = answer(child)?;
    written.map_err(Failure::during("Cannot give the file to Docker"))?;

    Ok(answer)
}

fn spawn(command: &mut Command) -> Result<Child, Failure> {
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| start_failure(&error))
}

fn answer(mut child: Child) -> Result<String, Failure> {
    let deadline = Instant::now() + TIMEOUT;
    let failure = || Failure::during("Cannot read the answer of Docker");

    while child.try_wait().map_err(failure())?.is_none() {
        if Instant::now() > deadline {
            child.kill().map_err(failure())?;
            child.wait().map_err(failure())?;
            return Err(Failure::refused(
                "Docker does not answer. Restart it, then try again.",
            ));
        }

        sleep(POLL_INTERVAL);
    }

    let output = child.wait_with_output().map_err(failure())?;

    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }

    Err(refusal(String::from_utf8_lossy(&output.stderr).trim()))
}

fn refusal(reason: &str) -> Failure {
    if reason.contains("unknown flag: --ansi") {
        return Failure::refused("Docker Compose is missing. Install it, then try again.");
    }

    let is_stopped = reason.to_lowercase().contains("connect to the docker");
    let advice = if is_stopped {
        "\nStart Docker, then try again."
    } else {
        ""
    };

    Failure::refused(format!("Docker answered: {reason}{advice}"))
}

pub(super) fn start_failure(error: &io::Error) -> Failure {
    if error.kind() == ErrorKind::NotFound {
        return Failure::refused(
            "Docker is missing. Find it at https://docs.docker.com/get-started/get-docker/, \
             start it, then try again.",
        );
    }

    Failure::refused(format!("Cannot start docker: {error}"))
}
