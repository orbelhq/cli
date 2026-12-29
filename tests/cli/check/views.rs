use crate::check::invoices::{LIST, VIEW, assert_accepts, assert_answers, invoices, write};
use crate::check::shop::{assert_accepted, check};

#[test]
fn lets_a_view_show_values() {
    for field in ["InvoiceId $id", "Payer $payer", "Label $label"] {
        let rest = format!("{VIEW} {{ public function __construct(public {field}) {{}} }}");
        assert_accepts("Application", ("class InvoiceView", &rest));
    }
}

#[test]
fn lets_a_view_have_the_name_of_an_entity() {
    let shop = invoices();
    for (name, field) in [
        ("Invoice", "Domain\\InvoiceId $id"),
        ("InvoiceList", "Application\\Invoice $first"),
    ] {
        shop.write(
            &format!("src/Orders/Application/{name}.php"),
            &format!(
                "<?php namespace App\\Orders\\Application; \
                 class {name} {VIEW} {{ public \\App\\Orders\\{field}; }}"
            ),
        );
    }

    assert_accepted(&shop);
}

#[test]
fn refuses_an_entity_in_a_view_that_shows_its_own_identifier() {
    let view =
        format!("{VIEW} {{ public \\App\\Orders\\Domain\\PaperId $id; public Invoice $invoice; }}");
    let shop = invoices();
    write(&shop, "Domain", ("class PaperId", "extends Key {}"));
    write(&shop, "Application", ("class Paper", &view));

    assert!(check(&shop).contains("a view does not send an entity"));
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
