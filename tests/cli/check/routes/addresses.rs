use crate::check::shop::{ROUTES, assert_accepts, assert_refused};

fn route(route: &str) -> String {
    format!("<?php\n\nuse Orbel\\Routing\\Route;\n\n{route};\n")
}

#[test]
fn refuses_an_address_with_more_than_two_levels() {
    for (method, inside, levels, last_two) in [
        ("get", "notes/{id}", "three", "lines/{lineId}/notes/{id}"),
        ("get", "invoice", "three", "lines/{lineId}/invoice"),
        ("search", "notes/{id}/pages", "four", "notes/{id}/pages"),
        ("delete", "a/b/c/d", "five or more", "c/d"),
        ("post", "notes/{id}", "three", "lines/{lineId}/notes/{id}"),
        ("post", "note/close", "three", "lines/{lineId}/note/close"),
    ] {
        let path = format!("/v1/orders/{{orderId}}/lines/{{lineId}}/{inside}");
        assert_refused(
            ROUTES,
            &route(&format!("Route::{method}('{path}', Any::class)")),
            &[&format!(
                ":5: an address has two levels at most, and {path} has {levels}. \
                 Keep the last two, like /v1/{last_two}. (H2)"
            )],
        );
    }
}

#[test]
fn accepts_two_levels_and_the_name_of_what_a_post_does() {
    for (method, path) in [
        ("get", "/v1/orders"),
        ("POST", "/v1/orders/{orderId}/lines/{lineId}/remove"),
        ("patch", "/v1/orders/{orderId}/lines/{lineId}"),
        ("search", "/v1/orders/{orderId}/lines"),
        ("delete", "/v1/profiles/current/sessions/{sessionId}"),
        (
            "post",
            "/v1/invoices/{invoiceId}/installments/{installmentId}/pay",
        ),
    ] {
        assert_accepts(
            ROUTES,
            &route(&format!("Route::{method}('{path}', Any::class)")),
        );
    }
}

#[test]
fn reads_only_the_addresses_of_the_project() {
    assert_accepts(
        "src/Orders/Infrastructure/HttpNoteGateway.php",
        "<?php namespace App\\Orders\\Infrastructure; final class HttpNoteGateway { \
         public function run() { Address::get('/v1/orders/1/lines/2/notes/3'); } }",
    );
}

#[test]
fn finds_the_address_in_any_place_and_in_pieces() {
    for route_of_three_levels in [
        "Route::get(action: Any::class, path: '/v1/a/{a}/b/{b}/c')",
        "Route::get('/v1/a/{a}' . '/b/{b}/c', Any::class)",
    ] {
        assert_refused(ROUTES, &route(route_of_three_levels), &["(H2)"]);
    }

    assert_accepts(
        ROUTES,
        &route("Route::get(\"/v1/a/{$b}/c/d/e\", Any::class)"),
    );
}
