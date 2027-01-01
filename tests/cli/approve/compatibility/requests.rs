use serde_json::{Value, json};

use super::{check_after, object, orders, refusals};

fn sent(schema: &Value) -> Value {
    orders(&json!({
        "requestBody": {"content": {"application/json": {"schema": schema}}}, "responses": {}
    }))
}

fn sent_after(before: &Value, now: &Value) -> String {
    check_after(&sent(before), &sent(now))
}

#[test]
fn a_field_that_a_client_sends_stays_accepted() {
    let before = object(
        &json!({"note": {"type": "string"}, "quantity": {"type": "integer"}}),
        &["quantity"],
    );
    let now = object(&json!({"quantity": {"type": "string"}}), &["quantity"]);

    assert_eq!(
        sent_after(&before, &now),
        refusals(&[
            "in its request, quantity was integer, and is now string",
            "it no longer accepts note"
        ])
    );
}

#[test]
fn a_client_never_has_to_send_more() {
    let place = object(&json!({"city": {"type": "string"}}), &["city"]);
    let before = object(&json!({"note": {"type": "string"}}), &[]);
    let optional = object(&json!({"note": {"type": "string"}, "place": place}), &[]);
    let required = object(
        &json!({"note": {"type": "string"}, "place": place}),
        &["note", "place"],
    );

    assert!(sent_after(&before, &optional).ends_with("compatibility: OK\ncheck: OK\n"));
    assert_eq!(
        sent_after(&before, &required),
        refusals(&["it now requires note", "it now requires place"])
    );
}

#[test]
fn reads_the_fields_of_each_item() {
    let lines = |price: Value| {
        let line = object(&json!({ "price": price }), &["price"]);
        object(
            &json!({"lines": {"type": "array", "items": line}}),
            &["lines"],
        )
    };

    assert_eq!(
        sent_after(
            &lines(json!({"type": ["string", "null"]})),
            &lines(json!({"type": "string"}))
        ),
        refusals(&["in its request, lines[].price was string or null, and is now string"])
    );
}

#[test]
fn a_parameter_follows_the_same_rules() {
    let with = |parameters: Value| orders(&json!({"parameters": parameters, "responses": {}}));
    let page = json!({"name": "limit", "in": "query", "schema": {"type": "integer"}});
    let city = json!({
        "name": "city", "in": "query", "required": true, "schema": {"type": "string"}
    });

    assert_eq!(
        check_after(&with(json!([page])), &with(json!([city]))),
        refusals(&["it no longer accepts limit", "it now requires city"])
    );
}

#[test]
fn a_form_that_holds_itself_is_read_once() {
    let mut project = orders(&json!({
        "requestBody": {"content": {"application/json": {
            "schema": {"$ref": "#/components/schemas/Part"}
        }}},
        "responses": {}
    }));
    project["openapi"]["components"]["schemas"]["Part"] = object(
        &json!({"parts": {"type": "array", "items": {"$ref": "#/components/schemas/Part"}}}),
        &["parts"],
    );

    assert!(check_after(&project, &project).ends_with("compatibility: OK\ncheck: OK\n"));
}

#[test]
fn a_limit_on_a_number_changes_no_type() {
    let quantity = |value: Value| object(&json!({ "quantity": value }), &[]);
    let free = quantity(json!({"type": "integer", "format": "int64"}));
    let limited = quantity(json!({"type": "integer", "minimum": 1}));

    assert!(sent_after(&free, &limited).ends_with("compatibility: OK\ncheck: OK\n"));
    assert!(sent_after(&limited, &free).ends_with("compatibility: OK\ncheck: OK\n"));
}

#[test]
fn a_text_can_become_free_but_not_the_reverse() {
    let id = |value: Value| object(&json!({ "id": value }), &[]);
    let free = id(json!({"type": "string"}));
    let uuid = id(json!({"type": "string", "format": "uuid"}));

    assert!(sent_after(&uuid, &free).ends_with("compatibility: OK\ncheck: OK\n"));
    assert_eq!(
        sent_after(&free, &uuid),
        refusals(&["in its request, id was string, and is now string (uuid)"])
    );
}

#[test]
fn a_body_can_appear_when_nobody_has_to_send_it() {
    let none = orders(&json!({"responses": {}}));
    let body = |is_required: bool| {
        orders(&json!({
            "requestBody": {"required": is_required, "content": {"application/json": {
                "schema": object(&json!({"note": {"type": "string"}}), &[])
            }}},
            "responses": {}
        }))
    };

    assert!(check_after(&none, &body(false)).ends_with("compatibility: OK\ncheck: OK\n"));
    assert_eq!(
        check_after(&none, &body(true)),
        refusals(&["it now requires a body"])
    );
    assert_eq!(
        check_after(&body(false), &none),
        refusals(&["it no longer accepts a body"])
    );
}

#[test]
fn a_file_changes_the_format_and_the_field() {
    let body = |format: &str, photo: Value| {
        let form = object(&json!({ "photo": photo }), &[]);
        orders(&json!({"requestBody": {"content": {format: {"schema": form}}}, "responses": {}}))
    };

    assert_eq!(
        check_after(
            &body("application/json", json!({"type": "string"})),
            &body("multipart/form-data", json!({}))
        ),
        refusals(&[
            "in its request, photo was string, and is now file",
            "it no longer accepts application/json"
        ])
    );
}

#[test]
fn a_value_stays_in_the_same_part_of_the_request() {
    let city = |place: &str| {
        let parameter = json!({"name": "city", "in": place, "schema": {"type": "string"}});
        orders(&json!({"parameters": [parameter], "responses": {}}))
    };

    assert_eq!(
        check_after(&city("query"), &city("header")),
        refusals(&["it no longer accepts city"])
    );
}
