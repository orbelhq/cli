use serde_json::{Value, json};

use crate::sandbox::Sandbox;

use super::{address, list_of, project};

const PATH: &str = "/v1/orders/{orderId}";

/// The text stays as it is: a value of `serde_json` would put the fields in another order.
fn lines_of_a_body(properties: &str) -> Vec<String> {
    let input = json!({"schema": {"$ref": "#/components/schemas/Input"}});
    let project = project_with(&json!({
        "paths": {PATH: {"post": {
            "requestBody": {"content": {"application/json": input}}, "responses": {}
        }}},
        "components": {"schemas": {
            "Input": {"type": "object", "properties": "PROPERTIES"},
            "Line": {"properties": {"quantity": {"minimum": 1, "maximum": 99}}},
        }}
    }));
    let answer = project.read("answer.json");
    project.write("answer.json", &answer.replace("\"PROPERTIES\"", properties));

    lines_of(&project)
}

fn project_with(openapi: &Value) -> Sandbox {
    let routes = json!([address("POST", PATH, &json!({}))]);

    project(&json!({"openapi": openapi, "routes": routes}))
}

fn lines_of(project: &Sandbox) -> Vec<String> {
    list_of(project)
        .lines()
        .skip(2)
        .map(|line| line.trim_start_matches("  - ").to_owned())
        .collect()
}

fn assert_limit(schema: &str, expected: &str) {
    assert_eq!(
        lines_of_a_body(&format!(r#"{{"note": {schema}}}"#)),
        [format!("note: {expected}")]
    );
}

#[test]
fn shows_the_length_of_a_text() {
    assert_limit(r#"{"maxLength": 200}"#, "up to 200 characters");
    assert_limit(r#"{"minLength": 3, "maxLength": 9}"#, "3 to 9 characters");
    assert_limit(r#"{"minLength": 2, "maxLength": 2}"#, "2 characters");
    assert_limit(
        r#"{"minLength": 1, "maxLength": 10000}"#,
        "1 to 10000 characters",
    );
    assert_limit(r#"{"maxLength": 1}"#, "up to 1 character");
}

#[test]
fn shows_the_values_that_a_field_accepts() {
    assert_limit(r#"{"minimum": -5, "maximum": 5}"#, "-5 to 5");
    assert_limit(
        r#"{"minimum": 1, "maximum": 9223372036854775807}"#,
        "at least 1",
    );
    assert_limit(r#"{"enum": ["a", "b", "c"]}"#, "a, b or c");
    assert_limit(r#"{"enum": [1, 2]}"#, "1 or 2");
}

#[test]
fn shows_the_size_of_a_list_and_of_its_items() {
    assert_limit(
        r#"{"minItems": 1, "maxItems": 100, "items": {}}"#,
        "1 to 100 items",
    );
    assert_limit(
        r#"{"maxItems": 10, "items": {"maxLength": 20}}"#,
        "up to 10 items, each up to 20 characters",
    );
    assert_limit(
        r#"{"maxItems": 1000, "items": {"enum": ["a", "b"]}}"#,
        "each a or b",
    );
}

#[test]
fn is_silent_about_a_field_without_any_limit() {
    let lines = lines_of_a_body(
        r#"{"text": {"maxLength": 10000}, "list": {"maxItems": 1000, "items": {}}, "paid": {},
            "total": {"minimum": -9223372036854775808, "maximum": 9223372036854775807}}"#,
    );

    assert!(lines.is_empty(), "{lines:?}");
}

#[test]
fn shows_the_fields_inside_a_field_in_the_order_of_the_code() {
    let lines = lines_of_a_body(
        r##"{"recipient": {"properties": {"name": {"maxLength": 50}}},
            "lines": {"maxItems": 5, "items": {"$ref": "#/components/schemas/Line"}},
            "comment": {"maxLength": 9}}"##,
    );

    assert_eq!(
        lines,
        [
            "recipient.name: up to 50 characters",
            "lines: up to 5 items",
            "lines.quantity: 1 to 99",
            "comment: up to 9 characters",
        ]
    );
}

fn lines_with(path: &str, parameters: &Value) -> Vec<String> {
    lines_of(&project_with(&json!({
        "paths": {path: {"post": {"parameters": parameters, "responses": {}}}},
        "components": {"schemas": {}}
    })))
}

#[test]
fn names_a_part_of_the_address_as_the_code_does() {
    let code = json!({"name": "code", "in": "path", "schema": {"maxLength": 8}});
    let reference = json!({"name": "X-Reference", "in": "header", "schema": {"maxLength": 40}});

    assert_eq!(
        lines_with("/v1/orders/{code}", &json!([code, reference])),
        [
            "orderId: up to 8 characters",
            "X-Reference: up to 40 characters"
        ]
    );
}

#[test]
fn shows_the_size_of_a_page_when_it_is_not_the_usual_one() {
    let limit = |smallest, largest| {
        json!({
            "name": "limit", "in": "query",
            "schema": {"minimum": smallest, "maximum": largest}
        })
    };
    let cursor = json!({"name": "cursor", "in": "query", "schema": {"maxLength": 10000}});

    for (parameters, expected) in [
        (json!([limit(1, 100), cursor]), vec![]),
        (json!([limit(1, 50), cursor]), vec!["limit: 1 to 50"]),
        (json!([limit(5, 100), cursor]), vec!["limit: 5 to 100"]),
        (json!([limit(1, 100)]), vec!["limit: 1 to 100"]),
    ] {
        assert_eq!(lines_with(PATH, &parameters), expected);
    }
}
