use crate::check::shop::{ACTION, ROUTES, action, assert_accepted, check, routes, shop};
use crate::sandbox::Sandbox;

const IMPORT: &str = "use App\\Users\\Application\\TeamOnly;";

/// A guard of the domain `Users`, which can also be an action.
fn shop_with_a_guard(layer: &str, interface: &str) -> Sandbox {
    let shop = shop();
    shop.write(
        &format!("src/Users/{layer}/TeamOnly.php"),
        &format!(
            "<?php namespace App\\Users\\{layer}; use Orbel\\Security\\Guard; final class \
             TeamOnly {interface} {{ public function run(): void {{}} }}"
        ),
    );

    shop
}

fn guarded_route(import: &str, guard: &str) -> String {
    routes(&format!(
        "{import}\nRoute::get('/v1/orders', CancelOrder::class)->guard({guard}::class)->public();"
    ))
}

#[test]
fn lets_a_route_name_the_guard_of_another_domain() {
    for (import, guard) in [
        (IMPORT, "TeamOnly"),
        ("", "\\App\\Users\\Application\\TeamOnly"),
    ] {
        let shop = shop_with_a_guard("Application", "implements Guard");
        shop.write(ROUTES, &guarded_route(import, guard));

        assert_accepted(&shop);
    }
}

#[test]
fn refuses_in_a_guard_what_is_not_one() {
    for (layer, interface) in [("Application", ""), ("EntryPoints", "implements Guard")] {
        let shop = shop_with_a_guard(layer, interface);
        let guard = format!("\\App\\Users\\{layer}\\TeamOnly");
        shop.write(ROUTES, &guarded_route("", &guard));

        let refusals = check(&shop);
        assert!(
            refusals.contains("->guard() takes a guard, and App\\Users")
                && refusals.contains("(S4)"),
            "{refusals}"
        );
    }
}

#[test]
fn refuses_every_other_use_of_the_guard_of_another_domain() {
    for (file, content) in [
        (ACTION, action(IMPORT, "")),
        (
            ROUTES,
            routes(&format!("{IMPORT}\nRoute::post('/v1/a', TeamOnly::class);")),
        ),
        (ROUTES, routes(&format!("{IMPORT}\nnew TeamOnly();"))),
        (ROUTES, routes(&format!("{IMPORT}\nTeamOnly::roles();"))),
    ] {
        let shop = shop_with_a_guard("Application", "implements Guard");
        shop.write(file, &content);

        assert!(check(&shop).contains("(S4)"), "{content}");
    }
}
