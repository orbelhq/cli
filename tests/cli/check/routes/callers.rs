use crate::check::shop::{ACTION, ROUTES, action, assert_accepted, check, routes, shop};
use crate::sandbox::Sandbox;

const IMPORT: &str = "use App\\Orders\\Infrastructure\\BadgeCallers;";

/// A class of the project that recognizes who calls.
fn shop_with_callers(domain: &str, interface: &str) -> Sandbox {
    let shop = shop();
    shop.write(
        &format!("src/{domain}/Infrastructure/BadgeCallers.php"),
        &format!(
            "<?php namespace App\\{domain}\\Infrastructure; use Orbel\\Http\\Server\\Callers; \
             final class BadgeCallers {interface} {{}}"
        ),
    );

    shop
}

fn accepting_route(import: &str, class: &str) -> String {
    routes(&format!(
        "{import}\nRoute::get('/v1/orders', CancelOrder::class)->accepts({class}::class);"
    ))
}

#[test]
fn lets_a_route_name_the_callers_that_it_accepts() {
    for (import, class) in [
        (IMPORT, "BadgeCallers"),
        ("", "\\App\\Orders\\Infrastructure\\BadgeCallers"),
        ("use Orbel\\Security\\ApiKeys\\ApiKeys;", "ApiKeys"),
    ] {
        let shop = shop_with_callers("Orders", "implements Callers");
        shop.write(ROUTES, &accepting_route(import, class));

        assert_accepted(&shop);
    }
}

#[test]
fn refuses_to_accept_a_class_that_recognizes_nobody() {
    let shop = shop_with_callers("Orders", "");
    shop.write(ROUTES, &accepting_route(IMPORT, "BadgeCallers"));

    let refusals = check(&shop);
    assert_eq!(refusals.matches("(S3)").count(), 1, "{refusals}");
}

#[test]
fn refuses_to_accept_the_callers_of_another_domain() {
    let shop = shop_with_callers("Users", "implements Callers");
    let import = "use App\\Users\\Infrastructure\\BadgeCallers;";
    shop.write(ROUTES, &accepting_route(import, "BadgeCallers"));

    let refusals = check(&shop);
    assert_eq!(refusals.matches("(S4)").count(), 1, "{refusals}");
}

#[test]
fn refuses_every_other_use_of_the_callers_in_a_route() {
    for code in [
        "",
        "new BadgeCallers();",
        "$route->middleware(BadgeCallers::class);",
        "Route::get('/v1/a', CancelOrder::class)->guard(BadgeCallers::class);",
    ] {
        let shop = shop_with_callers("Orders", "implements Callers");
        shop.write(ROUTES, &routes(&format!("{IMPORT}\n{code}")));

        assert!(check(&shop).contains("(S3)"), "{code}");
    }
}

#[test]
fn refuses_to_accept_the_callers_outside_a_route() {
    let shop = shop_with_callers("Orders", "implements Callers");
    shop.write(
        ACTION,
        &action(IMPORT, "$route->accepts(BadgeCallers::class);"),
    );

    let refusals = check(&shop);
    assert_eq!(refusals.matches("(S3)").count(), 1, "{refusals}");
}
