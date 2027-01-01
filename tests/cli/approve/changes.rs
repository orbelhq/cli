use serde_json::{Value, json};

use super::{GUARD, address, approve, project, set_routes, write_guard};
use crate::sandbox::{CORRECT, Sandbox};

const TEAM: &str = "App\\Users\\Application\\TeamOnly";

fn approved(routes: &Value) -> Sandbox {
    let project = project(routes);
    assert_eq!(approve(&project, &["--yes"]).code, Some(0));

    project
}

fn changes(project: &Sandbox) -> String {
    let output = approve(project, &[]).output;

    output
        .trim_start_matches(CORRECT)
        .trim_start_matches('\n')
        .to_owned()
}

#[test]
fn says_what_opens_and_what_closes() {
    let ended = json!({
        "deprecation": {"since": "2025-01-15", "until": "2025-06-30", "guide": "https://a.test"}
    });
    let project = approved(&json!([address("GET", "/v1/orders", &ended)]));
    set_routes(
        &project,
        &json!([address(
            "GET",
            "/v1/prices",
            &json!({"access": "public", "timeoutSeconds": 60})
        )]),
    );

    assert_eq!(
        changes(&project),
        "Opens\n- GET /v1/prices: public\n  - stops after 60 seconds\n\n\
         Closes\n- GET /v1/orders: signed in\n  - ends on 2025-06-30\n"
    );
}

#[test]
fn says_nothing_about_what_an_ai_can_use() {
    let project = approved(&json!([address("GET", "/v1/orders", &json!({}))]));
    let tool = json!({"tool": "Lists the orders."});
    set_routes(
        &project,
        &json!([
            address("GET", "/v1/orders", &tool),
            address("GET", "/v1/prices", &tool)
        ]),
    );

    assert_eq!(changes(&project), "Opens\n- GET /v1/prices: signed in\n");
}

#[test]
fn says_what_changes_for_an_address() {
    let limits = |requests| json!([{"requests": requests, "seconds": 60, "per": ["caller"]}]);
    let before = json!({"guards": [TEAM], "limits": limits(5), "timeoutSeconds": 60});
    let now = json!({"access": "public", "limits": limits(9), "timeoutSeconds": 60});
    let project = approved(&json!([address("GET", "/v1/orders/{id}", &before)]));

    set_routes(
        &project,
        &json!([address("GET", "/v1/orders/{orderId}", &now)]),
    );

    assert_eq!(
        changes(&project),
        "Changes\n- GET /v1/orders/{orderId}\n  - before: TeamOnly\n  - now: public\n  \
         - removed: 5 requests per minute for each caller\n  \
         - added: 9 requests per minute for each caller\n"
    );
}

#[test]
fn says_which_guard_has_another_code() {
    let project = approved(&json!([address(
        "GET",
        "/v1/orders",
        &json!({"guards": [TEAM]})
    )]));
    write_guard(&project, "return true;");

    assert_eq!(
        changes(&project),
        "Changes\n- src/Users/Application/TeamOnly.php changed: read again who it lets in\n"
    );
}

#[test]
fn asks_again_when_only_the_code_changed() {
    for (file, content) in [
        (
            "src/Orders/Domain/Order.php",
            "<?php\nnamespace App\\Orders\\Domain;\nfinal class Order { /* new */ }",
        ),
        (
            "migrations/20260102_000000_drop_orders.sql",
            "DROP TABLE orders;",
        ),
        ("composer.lock", ""),
    ] {
        let project = approved(&json!([]));
        let lock = project.read("composer.lock");
        project.write(
            file,
            &if content.is_empty() {
                format!("{lock}\n")
            } else {
                content.to_owned()
            },
        );

        assert_eq!(
            changes(&project),
            "No access and no limit changed. The code did.\n",
            "{file}"
        );
    }
}

#[test]
fn a_guard_replaced_by_another_of_the_same_name_is_shown() {
    let guarded_by =
        |guard: &str| json!([address("GET", "/v1/orders", &json!({"guards": [guard]}))]);
    let other = "App\\Orders\\Application\\TeamOnly";
    let project = approved(&guarded_by(TEAM));
    project.write(
        "src/Orders/Application/TeamOnly.php",
        &project.read(GUARD).replace("App\\Users", "App\\Orders"),
    );
    set_routes(&project, &guarded_by(other));

    assert_eq!(
        changes(&project),
        format!("Changes\n- GET /v1/orders\n  - before: {TEAM}\n  - now: {other}\n")
    );
}

#[test]
fn a_new_guard_never_hides_the_one_that_was_replaced() {
    let guarded_by =
        |guards: &[&str]| json!([address("GET", "/v1/orders", &json!({"guards": guards}))]);
    let project = approved(&guarded_by(&["Acme\\AdminOnly"]));
    set_routes(&project, &guarded_by(&["Other\\AdminOnly", TEAM]));

    assert_eq!(
        changes(&project),
        format!(
            "Changes\n- GET /v1/orders\n  - before: Acme\\AdminOnly\n  \
             - now: Other\\AdminOnly and {TEAM}\n"
        )
    );
}

#[test]
fn a_program_or_an_action_replaced_by_another_of_the_same_name_is_shown() {
    for (before, now, shown) in [
        (
            json!({"accepts": ["Acme\\Robots"]}),
            json!({"accepts": ["Other\\Robots"]}),
            "before: signed in, or with Acme\\Robots\n  - now: signed in, or with Other\\Robots",
        ),
        (
            json!({"feature": "refunds", "otherwise": "Acme\\Refund"}),
            json!({"feature": "refunds", "otherwise": "Other\\Refund"}),
            "removed: Acme\\Refund answers while the feature refunds is off\n  \
             - added: Other\\Refund answers while the feature refunds is off",
        ),
    ] {
        let project = approved(&json!([address("GET", "/v1/orders", &before)]));
        set_routes(&project, &json!([address("GET", "/v1/orders", &now)]));

        assert_eq!(
            changes(&project),
            format!("Changes\n- GET /v1/orders\n  - {shown}\n")
        );
    }
}

#[test]
fn an_action_replaced_by_another_of_the_same_name_is_shown() {
    let webhook = |action: &str| {
        let actions = json!({"access": "signature", "webhookActions": {"payment.paid": action}});
        json!([address("POST", "/v1/payments", &actions)])
    };
    let project = approved(&webhook("App\\Orders\\Application\\MarkAsPaid"));
    set_routes(&project, &webhook("App\\Users\\Application\\MarkAsPaid"));

    assert_eq!(
        changes(&project),
        "Changes\n- POST /v1/payments\n  \
         - removed: payment.paid: App\\Orders\\Application\\MarkAsPaid\n  \
         - added: payment.paid: App\\Users\\Application\\MarkAsPaid\n"
    );
}
