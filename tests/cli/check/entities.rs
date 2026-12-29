use crate::check::shop::{assert_accepted, check, shop};
use crate::sandbox::Sandbox;

/// `Invoice` is an aggregate, which holds the entity `Installment` and the value `Amount`.
fn invoices() -> Sandbox {
    let shop = shop();
    for (name, declaration) in [
        (
            "InvoiceId",
            "InvoiceId extends \\Orbel\\Domain\\Identifier {}",
        ),
        (
            "InstallmentId",
            "InstallmentId extends \\Orbel\\Domain\\Identifier {}",
        ),
        (
            "Amount",
            "Amount { public function __construct(public InvoiceId $id) {} }",
        ),
        (
            "Installment",
            "Installment { public function __construct(public InstallmentId $id) {} }",
        ),
        (
            "Invoice",
            "Invoice extends \\Orbel\\Domain\\AggregateRoot { public function __construct(\
             public InvoiceId $id, #[\\Orbel\\Domain\\ListOf(Installment::class)] \
             public private(set) array $installments, public Amount $amount) {} }",
        ),
    ] {
        write(&shop, "Domain", (name, declaration));
    }

    shop
}

fn write(shop: &Sandbox, layer: &str, (name, declaration): (&str, &str)) {
    let import = if layer == "Domain" {
        ""
    } else {
        "use App\\Orders\\Domain\\{Amount, Installment, Invoice, InvoiceId};"
    };
    shop.write(
        &format!("src/Orders/{layer}/{name}.php"),
        &format!("<?php namespace App\\Orders\\{layer}; {import} class {declaration}"),
    );
}

fn assert_answer(layer: &str, class: (&str, &str), answer: &str) {
    let shop = invoices();
    write(&shop, layer, class);

    assert_eq!(
        check(&shop).trim_end(),
        format!("src/Orders/{layer}/{}.php:1: {answer}", class.0),
        "{}",
        class.1
    );
}

#[test]
fn lets_an_aggregate_hold_its_entities_and_a_view_show_values() {
    let shop = invoices();
    write(
        &shop,
        "Application",
        (
            "InvoiceView",
            "InvoiceView extends \\Orbel\\Application\\View { public function __construct(\
             public InvoiceId $id, public Amount $amount) {} \
             public static function show(Invoice $invoice): self { return self::of($invoice); } }",
        ),
    );
    write(
        &shop,
        "Application",
        (
            "PayInvoice",
            "PayInvoice { public function run(Invoice $invoice): InvoiceView {} }",
        ),
    );
    write(
        &shop,
        "Domain",
        (
            "InvoiceRepository",
            "InvoiceRepository { public function save(Invoice $invoice) {} }",
        ),
    );

    assert_accepted(&shop);
}

#[test]
fn lets_other_classes_save_and_run_what_they_want() {
    let shop = invoices();
    for class in [
        (
            "PrinterGateway",
            "PrinterGateway { public function save(Installment $one) {} }",
        ),
        (
            "InvoiceReader",
            "InvoiceReader { public function run(): Invoice {} }",
        ),
    ] {
        write(&shop, "Infrastructure", class);
    }

    assert_accepted(&shop);
}

#[test]
fn answers_once_for_an_aggregate_of_another_domain() {
    let shop = invoices();
    shop.write(
        "src/Users/Domain/Badge.php",
        "<?php namespace App\\Users\\Domain; \
         class Badge { public \\App\\Orders\\Domain\\Invoice $invoice; }",
    );

    let refusals = check(&shop);
    assert_eq!(refusals.lines().count(), 1, "{refusals}");
    assert!(refusals.contains("(S4)"), "{refusals}");
}

#[test]
fn refuses_an_aggregate_inside_another_object_of_the_domain() {
    for declaration in [
        "Receipt { public function __construct(private readonly Invoice $invoice) {} }",
        "Receipt { public ?Invoice $invoice; }",
        "Receipt { #[\\Orbel\\Domain\\ListOf(Invoice::class)] public array $invoices; }",
    ] {
        assert_answer(
            "Domain",
            ("Receipt", declaration),
            "another aggregate is held by its identifier, not as App\\Orders\\Domain\\Invoice. \
             Hold an InvoiceId. (C6)",
        );
    }
}

#[test]
fn refuses_an_aggregate_that_holds_one_of_its_own_kind() {
    assert_answer(
        "Domain",
        (
            "Folder",
            "Folder extends \\Orbel\\Domain\\AggregateRoot { private ?self $parent; }",
        ),
        "another aggregate is held by its identifier, not as App\\Orders\\Domain\\Folder. \
         Hold a FolderId. (C6)",
    );
}

#[test]
fn refuses_a_repository_of_what_is_not_an_aggregate() {
    assert_answer(
        "Domain",
        (
            "InstallmentRepository",
            "InstallmentRepository { public function save(Installment $installment) {} }",
        ),
        "a repository saves an aggregate, and App\\Orders\\Domain\\Installment is not one. \
         Save the aggregate that holds it. (C6)",
    );
}

#[test]
fn refuses_an_entity_in_a_view() {
    for (entity, field) in [
        ("Invoice", "public Invoice $invoice"),
        ("Installment", "public ?Installment $next"),
        (
            "Installment",
            "#[\\Orbel\\Domain\\ListOf(Installment::class)] public array $installments",
        ),
    ] {
        let declaration = format!(
            "SaleView extends \\Orbel\\Application\\View {{ \
             public function __construct({field}) {{}} }}"
        );
        assert_answer(
            "Application",
            ("SaleView", &declaration),
            &format!(
                "a view does not send an entity, App\\Orders\\Domain\\{entity}. \
                 Show the fields that the client needs. (C12)"
            ),
        );
    }
}

#[test]
fn refuses_an_action_that_returns_an_entity() {
    for entity in ["Invoice", "Installment"] {
        assert_answer(
            "Application",
            (
                "PayInvoice",
                &format!("PayInvoice {{ public function run(): {entity} {{}} }}"),
            ),
            &format!(
                "an action does not return an entity, App\\Orders\\Domain\\{entity}. \
                 Return a view, like {entity}View. (C12)"
            ),
        );
    }
}
