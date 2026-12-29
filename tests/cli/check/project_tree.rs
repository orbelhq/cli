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
            refusals.starts_with(&format!(
                "{name}: the root of a project holds only src/, public/, tests/, "
            )) && refusals.contains("(S9)"),
            "{refusals}"
        );
    }
}

#[test]
fn refuses_in_public_all_but_its_index() {
    for name in ["upload.php", "logo.png", "images"] {
        let shop = shop();
        shop.write("public/index.php", "<?php");
        let file = if name == "images" {
            "images/logo.png"
        } else {
            name
        };
        shop.write(&format!("public/{file}"), "");

        assert_eq!(
            check(&shop).trim_end(),
            format!(
                "public/{name}: public/ holds only index.php. \
                 Move its code to src/, or remove it. (S9)"
            )
        );
    }
}

#[test]
fn leaves_the_files_of_tools_and_packages_alone() {
    let shop = shop();
    for file in [
        ".php-cs-fixer.dist.php",
        "vendor/orbel/framework/src/Any.php",
        "public/index.php",
        "public/.gitignore",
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
