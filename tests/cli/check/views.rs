use crate::check::invoices::{LIST, VIEW, assert_accepts, assert_answers, invoices, write};
use crate::check::shop::check;

#[test]
fn lets_a_view_show_values() {
    for field in ["InvoiceId $id", "Payer $payer", "Label $label"] {
        let rest = format!("{VIEW} {{ public function __construct(public {field}) {{}} }}");
        assert_accepts("Application", ("class InvoiceView", &rest));
    }
}

#[test]
fn refuses_an_entity_in_a_view() {
    for (entity, field) in [
        ("Invoice", "public Invoice $invoice"),
        ("Installment", "public ?Installment $next"),
        (
            "Installment",
            &format!("{LIST}(Installment::class)] public array $all"),
        ),
    ] {
        let rest = format!("{VIEW} {{ public function __construct({field}) {{}} }}");
        assert_answers(
            "Application",
            ("class SaleView", &rest),
            &format!(
                "a view does not send an entity, App\\Orders\\Domain\\{entity}. \
                 Show the fields that the client needs. (C12)"
            ),
        );
    }
}

#[test]
fn refuses_an_action_that_returns_an_entity() {
    for (entity, method) in [
        ("Invoice", "public function run(): Invoice {}"),
        (
            "Installment",
            &format!("{LIST}(Installment::class)] function run(): array {{}}"),
        ),
    ] {
        assert_answers(
            "Application",
            ("class PayInvoice", &format!("{{ {method} }}")),
            &format!(
                "an action does not return an entity, App\\Orders\\Domain\\{entity}. \
                 Return a view, like {entity}View. (C12)"
            ),
        );
    }
}

#[test]
fn knows_an_entity_whose_identifier_is_in_another_folder() {
    let shop = invoices();
    shop.write(
        "src/Orders/Domain/Ids/ParcelId.php",
        "<?php namespace App\\Orders\\Domain\\Ids; \
         class ParcelId extends \\Orbel\\Domain\\Identifier {}",
    );
    write(
        &shop,
        "Domain",
        ("class Parcel", "{ public Ids\\ParcelId $id; }"),
    );
    write(
        &shop,
        "Application",
        (
            "class SendParcel",
            "{ function run(): \\App\\Orders\\Domain\\Parcel {} }",
        ),
    );

    assert!(check(&shop).contains("(C12)"));
}
