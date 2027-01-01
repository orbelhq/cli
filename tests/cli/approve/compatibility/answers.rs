use serde_json::{Value, json};

use super::{check_after, object, orders, refusals};

fn read(status: &str, schema: &Value) -> Value {
    orders(&json!({
        "responses": {
            status: {"content": {"application/json": {"schema": schema}}},
            "default": {"content": {"application/problem+json": {"schema": {}}}}
        }
    }))
}

#[test]
fn a_field_that_a_client_reads_stays_there() {
    let before = object(
        &json!({"id": {"type": "string", "format": "uuid"}, "total": {"type": "string"}}),
        &["id", "total"],
    );
    let now = object(
        &json!({"total": {"anyOf": [{"type": "string"}, {"type": "null"}]}}),
        &["total"],
    );

    assert_eq!(
        check_after(&read("200", &before), &read("200", &now)),
        refusals(&[
            "in its answer, total was string, and is now string or null",
            "its answer no longer has id"
        ])
    );
}

#[test]
fn an_answer_can_gain_a_field_and_lose_a_null() {
    let before = object(&json!({"note": {"type": ["string", "null"]}}), &["note"]);
    let now = object(
        &json!({"note": {"type": "string"}, "total": {"type": "string"}}),
        &["note", "total"],
    );

    assert!(
        check_after(&read("200", &before), &read("200", &now))
            .ends_with("compatibility: OK\ncheck: OK\n")
    );
}

#[test]
fn the_status_of_a_success_stays_the_same() {
    let view = object(&json!({}), &[]);

    assert_eq!(
        check_after(&read("201", &view), &read("200", &view)),
        refusals(&["it can now answer 200"])
    );
}

#[test]
fn a_success_can_lose_one_of_its_answers_but_never_gains_one() {
    let view = object(&json!({"id": {"type": "string"}}), &["id"]);
    let one = read("200", &view);
    let mut two = one.clone();
    let refused = json!({"content": {}});
    two["openapi"]["paths"]["/v1/orders"]["post"]["responses"]["204"] = refused.clone();
    let mut documented = one.clone();
    documented["openapi"]["paths"]["/v1/orders"]["post"]["responses"]["429"] = refused;

    assert!(check_after(&two, &one).ends_with("compatibility: OK\ncheck: OK\n"));
    assert!(check_after(&one, &documented).ends_with("compatibility: OK\ncheck: OK\n"));
    assert_eq!(
        check_after(&one, &two),
        refusals(&["it can now answer 204"])
    );
}

#[test]
fn a_field_stays_in_each_form_of_an_answer() {
    let session = object(&json!({"token": {"type": "string"}}), &["token"]);
    let step = object(&json!({"step": {"type": "string"}}), &["step"]);
    let either = json!({"anyOf": [session, step]});

    assert!(
        check_after(&read("200", &either), &read("200", &session))
            .ends_with("compatibility: OK\ncheck: OK\n")
    );
    assert_eq!(
        check_after(&read("200", &session), &read("200", &either)),
        refusals(&["its answer does not always have token anymore"])
    );
}

#[test]
fn a_form_that_holds_itself_keeps_its_type() {
    let parts = |item: Value| {
        let mut project = read("200", &json!({"$ref": "#/components/schemas/Part"}));
        project["openapi"]["components"]["schemas"]["Part"] = object(
            &json!({"parts": {"type": "array", "items": item}}),
            &["parts"],
        );

        project
    };

    assert_eq!(
        check_after(
            &parts(json!({"type": "string"})),
            &parts(json!({"$ref": "#/components/schemas/Part"}))
        ),
        refusals(&["in its answer, parts[] was string, and is now object"])
    );
}

#[test]
fn a_view_that_can_be_null_keeps_its_fields() {
    let view = |fields: &Value| {
        let form = object(fields, &["id"]);
        let field = json!({"anyOf": [form, {"type": "null"}]});
        read("200", &object(&json!({"order": field}), &["order"]))
    };

    assert_eq!(
        check_after(&view(&json!({"id": {"type": "string"}})), &view(&json!({}))),
        refusals(&["its answer no longer has order.id"])
    );
}

#[test]
fn a_file_stays_a_file() {
    let mut file = read("200", &json!({}));
    file["openapi"]["paths"]["/v1/orders"]["post"]["responses"]["200"] =
        json!({"content": {"*/*": {"schema": {}}}});
    let view = read("200", &object(&json!({}), &[]));

    assert_eq!(
        check_after(&file, &view),
        refusals(&[
            "its answer can now be application/json",
            "its answer was file, and is now object"
        ])
    );
}
