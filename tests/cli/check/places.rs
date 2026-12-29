use crate::check::shop::{ENTITY, assert_refused, refusals};

#[test]
fn refuses_a_file_that_has_no_place() {
    for (file, rule) in [
        ("src/helpers.php", "(S9)"),
        ("src/Orders/Order.php", "(S1)"),
        ("src/Orders/Services/Order.php", "(S1)"),
        ("src/Orders/Domain/Values/Money.php", "(S5)"),
        ("src/Orders/Application/Errors/Refused.php", "(S5)"),
        ("src/Orders/Domain/Errors/More/Refused.php", "(S5)"),
        ("src/Shared/Application/Share.php", "(S6)"),
        ("src/Security/Domain/Account.php", "(S1)"),
        ("src/Security/Api/AccountRoutes.php", "(S1)"),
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
}
