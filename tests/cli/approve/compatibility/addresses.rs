use serde_json::{Value, json};

use super::check_after;
use crate::routes::address;
use crate::sandbox::CORRECT;

const GONE: &str = "GET /v1/orders: this address was approved, and nobody can call it anymore. \
                    Bring it back, announce its end with ->deprecated(since: …, until: …, \
                    guide: …), and remove it after that day. (H12)\n";

fn orders(differences: &Value) -> Value {
    json!({"routes": [address("GET", "/v1/orders", differences)]})
}

fn ending(until: &str) -> Value {
    orders(&json!({
        "deprecation": {"since": "2025-01-15", "until": until, "guide": "https://a.test"}
    }))
}

#[test]
fn an_approved_address_never_goes_away_unannounced() {
    let none = json!({"routes": []});

    assert_eq!(check_after(&orders(&json!({})), &none), GONE);
    assert!(check_after(&ending("2025-06-30"), &none).ends_with("compatibility: OK\ncheck: OK\n"));
    assert_eq!(
        check_after(&ending("9999-06-30"), &none),
        "GET /v1/orders: this address is promised until 9999-06-30, and nobody can call it \
         anymore. Bring it back until that day. (H14)\n"
    );
}

#[test]
fn a_feature_never_hides_an_approved_address() {
    let hidden = orders(&json!({"feature": "refunds"}));
    let answered = orders(&json!({"feature": "refunds", "otherwise": "App\\Orders\\Refuse"}));

    assert_eq!(
        check_after(&orders(&json!({})), &hidden),
        "GET /v1/orders: this address was approved, and a feature now hides it. Add otherwise to \
         ->feature(…), with the action that answers while the feature is off. (E13)\n"
    );
    assert!(
        check_after(&orders(&json!({})), &answered).ends_with("compatibility: OK\ncheck: OK\n")
    );
}

#[test]
fn an_address_that_a_feature_hid_can_go_away() {
    let hidden = orders(&json!({"feature": "refunds"}));

    assert!(
        check_after(&hidden, &json!({"routes": []})).ends_with("compatibility: OK\ncheck: OK\n")
    );
}

#[test]
fn reminds_of_an_address_that_ended() {
    let before = orders(&json!({}));

    assert_eq!(
        check_after(&before, &ending("2025-06-30")),
        format!(
            "{CORRECT}compatibility: OK\n\
         GET /v1/orders: this address ended on 2025-06-30. Remove its route. (H15)\ncheck: OK\n"
        )
    );
    assert!(
        check_after(&before, &ending("9999-06-30")).ends_with("compatibility: OK\ncheck: OK\n")
    );
}

#[test]
fn an_address_can_go_away_from_the_day_that_was_announced() {
    let day = |date: time::Date| check_after(&ending(&date.to_string()), &json!({"routes": []}));
    let today = time::OffsetDateTime::now_utc().date();

    assert!(day(today).ends_with("compatibility: OK\ncheck: OK\n"));
    assert!(day(today.next_day().unwrap()).ends_with("(H14)\n"));
}

#[test]
fn an_address_that_the_project_does_not_write_can_go_away() {
    let none = json!({"routes": []});
    let webhook = json!({
        "access": "signature", "webhookActions": {"payment.paid": "App\\Orders\\MarkAsPaid"}
    });

    for before in [json!({"domain": null}), webhook] {
        assert!(check_after(&orders(&before), &none).ends_with("compatibility: OK\ncheck: OK\n"));
    }
}

#[test]
fn an_address_can_move_to_a_package() {
    let before = orders(&json!({}));

    assert!(check_after(&before, &orders(&json!({"domain": null}))).ends_with(": OK\n"));
}

#[test]
fn the_name_of_a_part_of_the_address_is_free() {
    let with = |name: &str, kind: &str| {
        let path = format!("/v1/orders/{{{name}}}");
        let id = json!({
            "name": name, "in": "path", "required": true, "schema": {"type": kind}
        });
        json!({
            "openapi": {
                "paths": {&path: {"get": {"parameters": [id], "responses": {}}}},
                "components": {"schemas": {}}
            },
            "routes": [address("GET", &path, &json!({}))]
        })
    };
    let before = with("id", "string");

    assert!(check_after(&before, &with("orderId", "string")).ends_with(": OK\n"));
    assert!(
        check_after(&before, &with("orderId", "integer"))
            .contains("in its request, value 1 of the address was string, and is now integer")
    );
}
