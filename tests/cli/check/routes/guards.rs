use crate::check::shop::{
    ACTION, ROUTES, action, assert_accepted, assert_refused, check, routes, shop,
};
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
fn lets_a_guard_go_through_the_classes_and_interfaces_of_its_project() {
    let shop = shop_with_a_guard("Application", "extends RoleOnly");
    for (file, declaration) in [
        ("RoleOnly", "abstract class RoleOnly extends PersonOnly {}"),
        (
            "PersonOnly",
            "abstract class PersonOnly implements PersonGuard {}",
        ),
        (
            "PersonGuard",
            "interface PersonGuard extends \\Orbel\\Security\\Guard {}",
        ),
    ] {
        shop.write(
            &format!("src/Users/Application/{file}.php"),
            &format!("<?php namespace App\\Users\\Application; {declaration}"),
        );
    }
    shop.write(ROUTES, &guarded_route(IMPORT, "TeamOnly"));

    assert_accepted(&shop);
}

#[test]
fn refuses_beside_a_guard_the_import_of_another_class() {
    let shop = shop_with_a_guard("Application", "implements Guard");
    let imports = format!("{IMPORT}\nuse App\\Products\\Application\\ListProducts;");
    shop.write(ROUTES, &guarded_route(&imports, "TeamOnly"));

    let refusals = check(&shop);
    assert_eq!(refusals.matches("(S4)").count(), 1, "{refusals}");
    assert!(refusals.contains("ListProducts"), "{refusals}");
}

#[test]
fn keeps_the_rules_of_a_layer_for_what_a_guard_receives() {
    for class in ["App\\Orders\\Infrastructure\\Login", "Doctrine\\Login"] {
        assert_refused(
            ROUTES,
            &guarded_route(&format!("use {class};"), "Login"),
            &[class, "(S3)"],
        );
    }
}

#[test]
fn lets_a_route_name_a_guard_of_its_own_domain() {
    let shop = shop();
    shop.write(
        "src/Orders/Application/OwnerOnly.php",
        "<?php namespace App\\Orders\\Application; use Orbel\\Security\\Guard; \
         final class OwnerOnly implements \\Stringable, Guard {}",
    );
    let import = "use App\\Orders\\Application\\OwnerOnly;";
    shop.write(ROUTES, &guarded_route(import, "OwnerOnly"));

    assert_accepted(&shop);
}

#[test]
fn refuses_a_guard_that_the_project_does_not_have() {
    for (guard, name) in [
        ("CancelOrder", "App\\Orders\\Application\\CancelOrder"),
        // The `use` line is missing.
        ("TeamOnly", "TeamOnly"),
        ("\\Orbel\\Application\\Caller", "Orbel\\Application\\Caller"),
    ] {
        let answer = format!("->guard() takes a guard, and {name} is not one");
        assert_refused(ROUTES, &guarded_route("", guard), &[&answer, "(J53)"]);
    }
}

#[test]
fn ends_when_two_classes_extend_each_other() {
    let shop = shop_with_a_guard("Application", "extends RoleOnly");
    shop.write(
        "src/Users/Application/RoleOnly.php",
        "<?php namespace App\\Users\\Application; abstract class RoleOnly extends TeamOnly {}",
    );
    shop.write(ROUTES, &guarded_route(IMPORT, "TeamOnly"));

    assert!(check(&shop).contains("->guard() takes a guard"));
}

#[test]
fn says_once_that_an_imported_class_is_not_a_guard() {
    let shop = shop_with_a_guard("Application", "");
    shop.write(ROUTES, &guarded_route(IMPORT, "TeamOnly"));

    let refusals = check(&shop);
    assert_eq!(refusals.matches("(J53)").count(), 1, "{refusals}");
    assert!(refusals.contains("->guard() takes a guard"), "{refusals}");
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
                && refusals.contains("(J53)"),
            "{refusals}"
        );
    }
}

#[test]
fn refuses_every_other_use_of_the_guard_of_another_domain() {
    for (file, content) in [
        (ACTION, action(IMPORT, "")),
        (ACTION, action(IMPORT, "$route->guard(TeamOnly::class);")),
        (
            ROUTES,
            routes(&format!("{IMPORT}\n$route->middleware(TeamOnly::class);")),
        ),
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
