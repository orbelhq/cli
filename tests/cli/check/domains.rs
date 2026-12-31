mod events;

use crate::check::shop::{ACTION, ENTITY, action, assert_accepted, assert_refused, entity, shop};

#[test]
fn keeps_a_domain_out_of_another() {
    for (import, code) in [
        ("use App\\Products\\Domain\\Product;", ""),
        ("", "\\App\\Products\\Domain\\Product::class;"),
    ] {
        assert_refused(
            ACTION,
            &action(import, code),
            &["App\\Products\\Domain\\Product", "Gateway", "(S4)"],
        );
    }
}

#[test]
fn accepts_a_value_that_the_domains_share() {
    let shop = shop();
    shop.write(
        "src/Shared/Domain/Money.php",
        "<?php namespace App\\Shared\\Domain; final readonly class Money extends \
         \\Orbel\\Domain\\ValueObject {}",
    );
    shop.write(
        "src/Shared/Domain/Errors/CurrencyUnknown.php",
        "<?php namespace App\\Shared\\Domain\\Errors; final class CurrencyUnknown extends \
         \\Orbel\\Domain\\Error\\Invalid {}",
    );
    shop.write(ENTITY, &entity("use App\\Shared\\Domain\\Money;", ""));

    assert_accepted(&shop);
}

#[test]
fn refuses_an_aggregate_that_the_domains_share() {
    assert_refused(
        "src/Shared/Domain/Customer.php",
        "<?php namespace App\\Shared\\Domain; final class Customer extends \
         \\Orbel\\Domain\\AggregateRoot {}",
        &["aggregate", "(S6)"],
    );
}
