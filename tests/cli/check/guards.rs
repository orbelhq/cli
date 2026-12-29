use crate::check::shop::{ACTION, ROUTES, action, assert_accepted, check, routes, shop};
use crate::sandbox::Sandbox;

const GUARD: &str = "src/Users/Application/TeamOnly.php";

fn shop_with_a_guard(interface: &str) -> Sandbox {
    let shop = shop();
    shop.write(
        GUARD,
        &format!(
            "<?php namespace App\\Users\\Application; use Orbel\\Security\\Guard; final class \
             TeamOnly {interface} {{}}"
        ),
    );

    shop
}

#[test]
fn lets_a_route_name_the_guard_of_another_domain() {
    let shop = shop_with_a_guard("implements Guard");
    shop.write(ROUTES, &routes("use App\\Users\\Application\\TeamOnly;"));

    assert_accepted(&shop);
}

#[test]
fn keeps_every_other_class_of_a_domain_inside_it() {
    let import = "use App\\Users\\Application\\TeamOnly;";

    for (interface, file, content) in [
        ("", ROUTES, routes(import)),
        ("implements Guard", ACTION, action(import, "")),
    ] {
        let shop = shop_with_a_guard(interface);
        shop.write(file, &content);

        assert!(check(&shop).contains("(S4)"), "{file}");
    }
}
