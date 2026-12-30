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
    for name in ["SignIn", "SignInWithBadge", "SignInWithOtp2"] {
        assert_accepts(
            &path(name),
            &action(name, "start($caller, $id, $input->deviceName)"),
        );
    }
}

#[test]
fn refuses_other_letters_after_sign_in_with() {
    for name in [
        "SignInWith2fa",
        "SignInWithCarteÉtudiante",
        "SignInWithÉtudiant",
        "SignInWithStaff_Badge",
    ] {
        assert_refused(
            &path(name),
            &action(name, "start($caller, $id, null)"),
            &[&format!(
                ":2: after SignInWith comes a capital letter, then only digits and letters \
                 without accents. Rename {name}, like SignInWithBadge. (J15)"
            )],
        );
    }
}

#[test]
fn refuses_a_way_of_more_than_30_characters() {
    for (name, way) in [
        (
            "OTPCodeOfTheNorthBuildings",
            "otp_code_of_the_north_buildings",
        ),
        (
            "Pin2CodeOfTheNorthBuilding",
            "pin2_code_of_the_north_building",
        ),
    ] {
        let name = format!("SignInWith{name}");

        assert_refused(
            &path(&name),
            &action(&name, "start($caller, $id, null)"),
            &[&format!(
                ":2: the way to sign in has 30 characters at most, and {way} has 31. Shorten the \
                 name of the action, like SignInWithBadge. (J15)"
            )],
        );
    }
}

#[test]
fn accepts_a_way_of_30_characters() {
    let name = "SignInWithOTPCodeOfTheNorthBuilding";

    assert_accepts(&path(name), &action(name, "start($caller, $id, null)"));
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
