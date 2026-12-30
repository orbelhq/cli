use crate::check::shop::{assert_accepts, assert_refused};

fn path(name: &str) -> String {
    format!("src/Users/Application/{name}.php")
}

fn action(name: &str, call: &str) -> String {
    format!(
        "<?php namespace App\\Users\\Application; use Orbel\\Security\\Sessions; \
         final readonly class {name} {{ public function __construct(private Sessions $sessions) \
         {{}} public function run() {{\n return $this->sessions->{call}; }} }}"
    )
}

#[test]
fn refuses_another_name_for_an_action_that_opens_a_session() {
    for name in ["UseBadge", "SignInWith", "SignInWithout", "BadgeSignIn"] {
        assert_refused(
            &path(name),
            &action(name, "START($caller, $id, $input->deviceName)"),
            &[&format!(
                ":2: an action that opens a session is named SignIn or SignInWith…, because the \
                 list of sessions shows the way from this name. Rename {name}, like \
                 SignInWithBadge. (J15)"
            )],
        );
    }
}

#[test]
fn accepts_the_names_that_say_the_way() {
    for name in ["SignIn", "SignInWithBadge", "SignInWith2fa"] {
        assert_accepts(
            &path(name),
            &action(name, "start($caller, $id, $input->deviceName)"),
        );
    }
}

#[test]
fn lets_an_action_that_ends_a_session_have_its_own_name() {
    assert_accepts(&path("SignOut"), &action("SignOut", "end($caller)"));
}

#[test]
fn looks_only_at_the_application() {
    assert_accepts(
        "src/Users/Infrastructure/BadgeReader.php",
        &action("BadgeReader", "start($caller, $id, null)")
            .replace("Application", "Infrastructure"),
    );
}
