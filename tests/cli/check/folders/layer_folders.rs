use std::os::unix::fs::symlink;

use crate::check::shop::{assert_accepted, assert_refused, check, shop};

#[test]
fn lets_a_project_arrange_the_inside_of_a_layer() {
    let shop = shop();
    for (folder, class) in [
        ("Orders/Domain/Values", "Weight"),
        ("Orders/Domain/Events", "OrderPlaced"),
        ("Orders/Application/Checkout/Payment", "PayOrder"),
        ("Shared/Domain/Money", "Price"),
    ] {
        let namespace = folder.replace('/', "\\");
        shop.write(
            &format!("src/{folder}/{class}.php"),
            &format!("<?php namespace App\\{namespace}; final class {class} {{}}"),
        );
    }
    shop.write(
        "src/Orders/Domain/Errors/Shipping/ParcelLost.php",
        "<?php namespace App\\Orders\\Domain\\Errors\\Shipping; \
         final class ParcelLost extends \\Orbel\\Domain\\Error\\Missing {}",
    );
    shop.write(
        "src/Orders/EntryPoints/Checkout/CheckoutListeners.php",
        "<?php Orbel\\Jobs\\Listen::to('OrderPlaced', App\\Orders\\Application\\ShipOrder::class);",
    );
    shop.write("src/Notifications/Infrastructure/Sms/Channels.php", "<?php");

    assert_accepted(&shop);
}

#[test]
fn applies_the_rules_of_a_layer_in_its_folders() {
    assert_refused(
        "src/Orders/Domain/Values/Weight.php",
        "<?php namespace App\\Orders\\Domain\\Values; use App\\Orders\\Application\\CancelOrder; \
         final class Weight { public CancelOrder $cancel; }",
        &["(S3)"],
    );
    assert_refused(
        "src/Orders/Infrastructure/Reports/SqlReportQueries.php",
        "<?php namespace App\\Orders\\Infrastructure\\Reports; use Orbel\\Persistence\\Database; \
         final class SqlReportQueries { public Database $database; }",
        &["(D2)"],
    );
}

#[test]
fn keeps_the_errors_and_the_events_directly_in_the_domain() {
    for (file, folder) in [
        ("Domain/Checkout/Errors/CartEmpty.php", "Errors"),
        ("Domain/Checkout/Events/OrderPlaced.php", "Events"),
        ("Domain/Errors/Events/OrderPlaced.php", "Events"),
        ("Application/Errors/CartEmpty.php", "Errors"),
    ] {
        let answer = format!(
            "Errors/ and Events/ stay directly in Domain/. \
             Move the file to src/Orders/Domain/{folder}/, or rename the folder. (S5)"
        );
        assert_refused(&format!("src/Orders/{file}"), "<?php", &[&answer]);
    }
}

#[test]
fn keeps_a_refusal_of_the_business_with_the_errors() {
    for (folder, parent) in [
        ("Domain", "\\Orbel\\Domain\\Error\\Invalid"),
        ("Domain/Checkout", "\\Orbel\\Domain\\Error\\Conflict"),
        ("Application", "\\Orbel\\Domain\\Error\\Missing"),
        (
            "Domain",
            "\\App\\Orders\\Domain\\Errors\\OrderAlreadyShipped",
        ),
    ] {
        let namespace = folder.replace('/', "\\");
        assert_refused(
            &format!("src/Orders/{folder}/CartEmpty.php"),
            &format!(
                "<?php namespace App\\Orders\\{namespace}; class CartEmpty extends {parent} {{}}"
            ),
            &["a refusal of the business stays in Domain/Errors/. \
               Move the file to src/Orders/Domain/Errors/. (S5)"],
        );
    }
}

#[test]
fn says_where_a_file_in_a_folder_named_like_a_layer_goes() {
    assert_refused(
        "src/Orders/Domain/Application/Order.php",
        "<?php",
        &[
            "a folder inside a layer cannot have the name of a layer. Move the file to \
             src/Orders/Application/, or rename the folder. (S5)",
        ],
    );
}

#[test]
fn refuses_a_layer_without_a_file() {
    let shop = shop();
    shop.write("src/Billing/Domain/.gitkeep", "");
    symlink(
        "nobody@computer",
        shop.path("src/Billing/Domain/.#Invoice.php"),
    )
    .unwrap();
    std::fs::create_dir_all(shop.path("src/Orders/Drafts")).unwrap();
    std::fs::create_dir_all(shop.path("src/Products/Application/Checkout")).unwrap();

    assert_eq!(
        check(&shop).lines().collect::<Vec<_>>(),
        ["src/Billing/Domain", "src/Products/Application"].map(|layer| format!(
            "{layer}: an empty layer is not created. Remove this folder. (S2)"
        ))
    );
}

#[test]
fn keeps_a_layer_that_holds_another_file_than_code() {
    let shop = shop();
    shop.write("src/Billing/Domain/Rates/rates.json", "{}");

    assert_accepted(&shop);
}
