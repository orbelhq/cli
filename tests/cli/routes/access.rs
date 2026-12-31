use serde_json::{Value, json};

use super::lines_of_an_address;

const API_KEYS: &str = "Orbel\\Security\\ApiKeys\\ApiKeys";
const SIGNED_REQUESTS: &str = "Orbel\\Security\\ApiKeys\\SignedRequests";
const TEAM: &str = "App\\Users\\Application\\TeamOnly";
const ADMIN: &str = "App\\Users\\Application\\AdminOnly";
const BADGES: &str = "App\\Badges\\Infrastructure\\BadgeCallers";

fn assert_access(differences: &Value, expected: &str) {
    assert_eq!(lines_of_an_address(differences), expected);
}

#[test]
fn shows_who_can_call_an_address() {
    assert_access(&json!({}), "signed in");
    assert_access(&json!({"access": "public"}), "public");
    assert_access(&json!({"access": "signature"}), "signed by the sender");
}

#[test]
fn shows_the_guards_that_judge_the_caller() {
    assert_access(&json!({"guards": [TEAM]}), "TeamOnly");
    assert_access(&json!({"guards": [TEAM, ADMIN]}), "TeamOnly and AdminOnly");
    assert_access(
        &json!({"guards": [TEAM], "access": "public"}),
        "TeamOnly, public",
    );
}

#[test]
fn shows_the_programs_that_can_call_an_address() {
    assert_access(
        &json!({"accepts": [API_KEYS, SIGNED_REQUESTS]}),
        "signed in, or with an API key, or with a signed request",
    );
    assert_access(
        &json!({"accepts": [BADGES]}),
        "signed in, or with BadgeCallers",
    );
}

#[test]
fn a_program_does_not_go_around_a_guard() {
    assert_access(
        &json!({"guards": [TEAM], "accepts": [API_KEYS]}),
        "TeamOnly, signed in or with an API key",
    );
}

#[test]
fn shows_what_a_sign_in_must_prove() {
    assert_access(
        &json!({"recentLogin": true}),
        "signed in less than 10 minutes ago",
    );
    assert_access(
        &json!({"guards": [TEAM], "recentLogin": true}),
        "TeamOnly, signed in less than 10 minutes ago",
    );
    assert_access(
        &json!({"access": "public", "withoutMfa": true}),
        "public, without a second sign-in step",
    );
}
