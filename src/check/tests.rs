use std::time::{Duration, Instant};

use super::tool::Tool;
use crate::failure::Failure;
use crate::project::Project;
use crate::watchdog::{self, Program};
use crate::{print, program};

const PHP_UNIT: Tool = Tool {
    name: "PHPUnit",
    program: "phpunit",
    packages: "phpunit/phpunit",
    settings: "phpunit.xml",
};

const LONGEST_WAIT: Duration = Duration::from_secs(60 * 60);

/// The person follows the tests, and reads what each one writes.
pub(super) fn run(project: &Project) -> Result<(), Failure> {
    PHP_UNIT.require(project)?;
    let begin = Instant::now();
    let tests = Program {
        command: program::tests_in_a_group(project),
        time_to_stop: Duration::ZERO,
        failure: program::start_failure,
    };

    match watchdog::run(tests, || begin.elapsed() > LONGEST_WAIT)? {
        Some(status) if status.success() => print("tests: OK\n"),
        Some(_) => Err(Failure::refused(
            "The tests do not pass. Correct the first error above, then try again. To run only \
             the tests: orbel test",
        )),
        None => Err(Failure::refused(
            "The tests did not finish after one hour, so orbel stopped them. To see which one was \
             running: orbel test --debug",
        )),
    }
}
