use crate::check::invoices::{
    AGGREGATE, LIST, VALUE, assert_accepts, assert_answers, invoices, write,
};
use crate::check::shop::check;

#[test]
fn lets_the_business_receive_an_aggregate() {
    for (class, rest) in [
        ("class RefundPolicy", "{ private Invoice $invoice; }"),
        (
            "class Receipt",
            &format!("{AGGREGATE} {{ public function __construct(Invoice $invoice) {{}} }}"),
        ),
        (
            "class Receipt",
            &format!("{AGGREGATE} {{ #[Shown(Invoice::class)] public $x; }}"),
        ),
    ] {
        assert_accepts("Domain", (class, rest));
    }
}

#[test]
fn lets_the_other_layers_use_an_entity() {
    for (layer, class, rest) in [
        (
            "Application",
            "class InvoicePrinter",
            "{ private Invoice $invoice; }",
        ),
        (
            "Application",
            "class PayInvoice",
            "{ function run(Invoice $one): int {} }",
        ),
        (
            "Infrastructure",
            "class SqlPaperRepository",
            "{ private function save(Installment $one) {} }",
        ),
        (
            "Infrastructure",
            "class PrinterGateway",
            "{ function save(Installment $one) {} }",
        ),
        (
            "Infrastructure",
            "class InvoiceReader",
            "{ function run(): Invoice {} }",
        ),
    ] {
        assert_accepts(layer, (class, rest));
    }
}

#[test]
fn lets_a_repository_save_an_aggregate_with_other_values() {
    assert_accepts(
        "Domain",
        (
            "interface InvoiceRepository",
            "{ public function save(Invoice $invoice, ?InvoiceId $previous = null): void; }",
        ),
    );
}

#[test]
fn answers_once_for_an_aggregate_of_another_domain() {
    let shop = invoices();
    shop.write(
        "src/Users/Domain/Badge.php",
        "<?php namespace App\\Users\\Domain; class Badge extends \\Orbel\\Domain\\AggregateRoot \
         { public \\App\\Orders\\Domain\\Invoice $invoice; }",
    );

    let refusals = check(&shop);
    assert_eq!(refusals.lines().count(), 1, "{refusals}");
    assert!(refusals.contains("(S4)"), "{refusals}");
}

#[test]
fn refuses_an_aggregate_inside_what_the_business_stores() {
    for rest in [
        format!("{AGGREGATE} {{ public ?Invoice $invoice; }}"),
        format!("{VALUE} {{ public Label|Invoice $invoice; }}"),
        "{ public ReceiptId $id; public Invoice $invoice; }".to_owned(),
        format!("{AGGREGATE} {{ {LIST}(Invoice::class)] public array $invoices; }}"),
    ] {
        assert_receipt_refused(&rest);
    }
}

#[test]
fn refuses_an_aggregate_that_the_constructor_keeps() {
    for modifier in ["private", "readonly", "private(set)", "final"] {
        assert_receipt_refused(&format!(
            "{AGGREGATE} {{ public function __construct({modifier} Invoice $invoice) {{}} }}"
        ));
    }
}

fn assert_receipt_refused(rest: &str) {
    let shop = invoices();
    write(&shop, "Domain", ("class ReceiptId", "extends Key {}"));
    write(&shop, "Domain", ("class Receipt", rest));

    assert_eq!(
        check(&shop).trim_end(),
        "src/Orders/Domain/Receipt.php:3: another aggregate is held by its identifier, \
         not as App\\Orders\\Domain\\Invoice. Hold an InvoiceId. (C6)",
        "{rest}"
    );
}

#[test]
fn refuses_an_aggregate_that_holds_one_of_its_own_kind() {
    let list = format!("{LIST}(self::class)] private array $children;");
    for (name, identifier, field) in [
        ("Folder", "a FolderId", "private ?self $parent;"),
        ("Order", "an OrderId", &list),
    ] {
        assert_answers(
            "Domain",
            (
                &format!("class {name}"),
                &format!("{AGGREGATE} {{ {field} }}"),
            ),
            &format!(
                "another aggregate is held by its identifier, not as App\\Orders\\Domain\\{name}. \
                 Hold {identifier}. (C6)"
            ),
        );
    }
}

#[test]
fn refuses_a_repository_of_what_is_not_an_aggregate() {
    assert_answers(
        "Domain",
        (
            "interface InstallmentRepository",
            "{ public function Save(Installment $installment): void; }",
        ),
        "a repository saves an aggregate, and App\\Orders\\Domain\\Installment is not one. \
         Save the aggregate that holds it. (C6)",
    );
}
