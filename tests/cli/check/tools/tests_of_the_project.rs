use std::process::Output;

use super::{check_on_a_machine, project};
use crate::sandbox::text;

fn check_with_tests(script: &str) -> Output {
    let project = project();
    project.write("vendor/bin/phpunit", script);

    project.orbel(&["check"]).env_remove("CI").output().unwrap()
}

#[test]
fn shows_what_the_tests_write_before_it_refuses_them() {
    let output = check_with_tests("echo '1) OrderTest::testIsEmpty'\nexit 1");

    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        text(&output.stdout),
        "formatting: OK\nlayers: OK\nPHPStan: OK\n1) OrderTest::testIsEmpty\n"
    );
    assert_eq!(
        text(&output.stderr),
        "The tests do not pass. Correct the first error above, then try again. To run only the \
         tests: orbel test\n"
    );
}

#[test]
fn shows_what_the_tests_write_to_the_errors() {
    let output = check_with_tests("echo 'Fatal error' >&2\nexit 255");

    assert!(text(&output.stderr).starts_with("Fatal error\nThe tests do not pass."));
}

#[test]
fn a_test_can_write_bytes_that_are_no_text() {
    let output = check_with_tests("printf '\\377\\376'");

    assert_eq!(output.status.code(), Some(0));
}

/// The signals of the system stop a program that touches the terminal of another group.
const TOUCHES_THE_TERMINAL: &str = "sh -c 'kill -TTOU $$; kill -TTIN $$; : > went-on' &
for _ in 1 2 3 4 5 6 7 8 9 10; do
    [ -f went-on ] && exit 0
    sleep 1
done
exit 1";

#[test]
fn a_test_that_reads_or_changes_the_terminal_goes_on() {
    let output = check_with_tests(TOUCHES_THE_TERMINAL);

    assert_eq!(output.status.code(), Some(0), "{output:?}");
}

#[test]
fn the_tests_never_receive_the_settings_of_the_project() {
    let project = project();
    project.write(".env", "DATABASE_URL=sqlite:data/real.db\n");
    project.write("vendor/bin/phpunit", "[ -z \"$DATABASE_URL\" ]");

    assert_eq!(check_on_a_machine(&project).0, Some(0));
}

#[test]
fn a_project_without_phpunit_learns_how_to_install_it() {
    let project = project();
    std::fs::remove_file(project.path("vendor/bin/phpunit")).unwrap();

    let (code, refusal) = check_on_a_machine(&project);

    assert_eq!(code, Some(1));
    assert_eq!(
        refusal,
        "PHPUnit is missing in this project. Run: composer require --dev phpunit/phpunit\n"
    );
}
