use std::os::unix::fs::symlink;

use crate::check::shop::{ENTITY, assert_accepted, assert_refused, check, entity, refusals, shop};

#[test]
fn refuses_a_file_that_has_no_place() {
    for (file, rule) in [
        ("src/helpers.php", "(S9)"),
        ("src/Orders/Order.php", "(S1)"),
        ("src/Orders/Services/Order.php", "(S1)"),
        ("src/Orders/Domain/Domain/Order.php", "(S5)"),
        ("src/Orders/Domain/Sales/Application/Order.php", "(S5)"),
        ("src/Shared/Domain/Application/Share.php", "(S6)"),
        ("src/Shared/Application/Share.php", "(S6)"),
        ("src/Shared/Domain/Events/OrderPlaced.php", "(S6)"),
        ("src/Orders/Api/OrderRoutes.php", "(S1)"),
    ] {
        assert_refused(file, "<?php", &[rule]);
    }
}

#[test]
fn lets_a_project_arrange_the_inside_of_a_layer() {
    let shop = shop();
    for (folder, class) in [
        ("Orders/Domain/Values", "Weight"),
        ("Orders/Domain/Errors/Shipping", "OrderLost"),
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
        "src/Orders/EntryPoints/Checkout/CheckoutRoutes.php",
        "<?php",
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
             Move the file to src/Orders/Domain/{folder}/. (S5)"
        );
        assert_refused(&format!("src/Orders/{file}"), "<?php", &[&answer]);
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
fn refuses_a_class_that_is_not_the_one_of_its_file() {
    for content in [
        "<?php namespace App\\Orders\\Domain; final class Line {}",
        "<?php namespace App\\Products\\Domain; final class OrderLine {}",
        "<?php namespace App\\Orders\\Domain; final class OrderLine {} enum Kind {}",
    ] {
        assert_refused(
            "src/Orders/Domain/OrderLine.php",
            content,
            &["App\\Orders\\Domain\\OrderLine", "(N1)"],
        );
    }
}

#[test]
fn says_where_the_code_cannot_be_read() {
    let refusals = refusals(ENTITY, "<?php\n\nfinal class {");

    assert!(
        refusals.starts_with("src/Orders/Domain/Order.php:3: "),
        "{refusals}"
    );
    assert!(!refusals.contains(".."), "{refusals}");
}

#[test]
fn refuses_code_outside_the_folders_of_a_project() {
    for (file, name) in [
        ("helpers.php", "helpers.php"),
        ("config/app.php", "config"),
        ("lib/tools/Tool.php", "lib"),
        ("config/app.yaml", "config"),
    ] {
        let refusals = refusals(file, "<?php");

        assert_eq!(refusals.lines().count(), 1, "{refusals}");
        assert!(
            refusals.starts_with(&format!("{name}: ")) && refusals.contains("(S9)"),
            "{refusals}"
        );
    }
}

#[test]
fn leaves_the_files_of_tools_and_packages_alone() {
    let shop = shop();
    for file in [
        ".php-cs-fixer.dist.php",
        "vendor/orbel/framework/src/Any.php",
        "tests/Orders/CancelOrderTest.php",
        "migrations/2028_01_01_orders.php",
        "docs/example.php",
        "deploy/deploy.php",
        "data/files/a.php",
        "node_modules/flatted/flatted.php",
        "build/report.php",
        "compose.yaml",
        "src/Orders/Domain/._Order.php",
    ] {
        shop.write(file, "<?php");
    }

    assert_accepted(&shop);
}

#[test]
fn refuses_a_file_without_a_class_outside_the_entry_points() {
    assert_refused(
        "src/Orders/Domain/helpers.php",
        "<?php namespace App\\Orders\\Domain; function total(): int { return 1; }",
        &["no class", "(N1)"],
    );
}

#[test]
fn lets_only_the_channels_of_notifications_have_no_class() {
    for file in [
        "src/Notifications/Infrastructure/OrangeSms.php",
        "src/Notifications/Domain/Channels.php",
        "src/Orders/Infrastructure/Channels.php",
    ] {
        assert_refused(file, "<?php", &["no class", "(N1)"]);
    }
}

#[test]
fn reads_a_file_that_is_not_in_utf_8() {
    let shop = shop();
    let mut content = entity("", "time(); // ").into_bytes();
    content.extend([b'/', b'/', 0xe9]);
    std::fs::write(shop.path(ENTITY), content).unwrap();

    assert!(check(&shop).contains("(C7)"));
}

#[test]
fn reads_a_folder_once_when_a_link_leads_back_to_it() {
    let shop = shop();
    shop.write("src/helpers.php", "<?php");
    symlink(shop.path("src"), shop.path("src/Loop")).unwrap();

    let refusals = check(&shop);
    assert_eq!(refusals.lines().count(), 1, "{refusals}");
}

#[test]
fn no_name_of_a_domain_is_reserved() {
    let shop = shop();
    shop.write("src/Security/EntryPoints/AccountRoutes.php", "<?php");

    assert_accepted(&shop);
}
