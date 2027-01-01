use serde_json::{Value, json};

use super::lines_of_an_address;

fn assert_limit(differences: &Value, expected: &str) {
    assert_eq!(
        lines_of_an_address(differences),
        format!("signed in\n  - {expected}")
    );
}

#[test]
fn shows_what_limits_an_address() {
    assert_limit(&json!({"timeoutSeconds": 60}), "stops after 60 seconds");
    assert_limit(&json!({"timeoutSeconds": 1}), "stops after 1 second");
    assert_limit(
        &json!({"signInField": "email"}),
        "wrong tries are limited for each email",
    );
    assert_limit(
        &json!({"webhookActions": {"payment.succeeded": "App\\Orders\\MarkOrderPaid"}}),
        "payment.succeeded: MarkOrderPaid",
    );
}

#[test]
fn shows_what_an_ai_can_use() {
    assert_limit(
        &json!({"tool": "Places an order\n    for the person."}),
        "an AI can use it: Places an order for the person.",
    );
    assert_eq!(lines_of_an_address(&json!({"tool": null})), "signed in");
}

#[test]
fn an_address_with_another_answer_is_never_closed_by_its_feature() {
    let feature = "instant-refund";

    assert_limit(
        &json!({"feature": feature, "otherwise": null}),
        "only while the feature instant-refund is on",
    );
    assert_limit(
        &json!({"feature": feature, "otherwise": "App\\Orders\\RefundByHand"}),
        "RefundByHand answers while the feature instant-refund is off",
    );
}

#[test]
fn shows_the_size_of_what_an_address_receives() {
    assert_limit(
        &json!({"files": [{"field": "photo", "maxMegabytes": 5}]}),
        "photo: up to 5 MB",
    );
    assert_limit(
        &json!({"maxBodyBytes": 5_242_880}),
        "whole request: up to 5 MB",
    );
    assert_limit(
        &json!({"maxBodyBytes": 512_000}),
        "whole request: up to 500 KB",
    );
}

#[test]
fn is_silent_about_the_usual_size() {
    assert_eq!(
        lines_of_an_address(&json!({"maxBodyBytes": 1_048_576})),
        "signed in"
    );
}

fn assert_rate(rate: &Value, expected: &str) {
    assert_limit(&json!({"limits": [rate]}), expected);
}

#[test]
fn shows_how_often_an_address_can_be_called() {
    assert_rate(
        &json!({"requests": 10, "seconds": 3_600, "per": ["caller"]}),
        "10 requests per hour for each caller",
    );
    assert_rate(
        &json!({"requests": 1, "seconds": 86_400, "per": ["email"]}),
        "1 request per day for each email",
    );
    assert_rate(
        &json!({"requests": 5, "seconds": 900, "per": ["ip"]}),
        "5 requests per 15 minutes for each IP address",
    );
    assert_rate(
        &json!({"requests": 3, "seconds": 90, "per": ["phone", "ip"]}),
        "3 requests per 90 seconds for each pair of phone and IP address",
    );
    assert_rate(
        &json!({"requests": 2, "seconds": 60, "per": ["phone", "code", "ip"]}),
        "2 requests per minute for each set of phone, code and IP address",
    );
}

#[test]
fn shows_the_day_when_an_address_ends() {
    let end = json!({"since": "2026-01-15", "until": "2026-06-30", "guide": "https://a.test"});

    assert_eq!(
        lines_of_an_address(&json!({"deprecation": end})),
        "signed in\n  - ends on 2026-06-30"
    );
}
