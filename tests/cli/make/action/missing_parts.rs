use super::refusals::refused;
use super::{ENTITY, ROUTES, add_address, add_aggregate, change, make, project_with_invoices};

const REPOSITORY: &str = "src/Invoices/Domain/InvoiceRepository.php";
const VIEW: &str = "src/Invoices/Application/InvoiceView.php";

/// The file, what changes in it, and the reason that the person reads.
const MISSING_PARTS: [(&str, [&str; 2], &str); 18] = [
    (
        REPOSITORY,
        ["InvoiceId $id, OwnerId $ownerId", "InvoiceId $id"],
        "finds Invoice without its owner, so any signed in user could run this action",
    ),
    (
        REPOSITORY,
        [
            "InvoiceId $id, OwnerId $ownerId",
            "OwnerId $ownerId, InvoiceId $id",
        ],
        "needs InvoiceRepository, with get(InvoiceId $id, OwnerId $ownerId)",
    ),
    (
        REPOSITORY,
        ["OwnerId $ownerId", "Owner $owner"],
        "needs InvoiceRepository",
    ),
    (
        REPOSITORY,
        ["function save(", "function keep("],
        "and save(Invoice $invoice)",
    ),
    (
        REPOSITORY,
        ["Invoice $invoice)", "Invoice $invoice, int $version)"],
        "and save(Invoice $invoice)",
    ),
    (
        VIEW,
        ["class InvoiceView", "class InvoiceSummary"],
        "needs InvoiceView, a class of src/Invoices/Application that extends View",
    ),
    (VIEW, [" extends View", ""], "needs InvoiceView"),
    (
        ENTITY,
        [" extends AggregateRoot", ""],
        "No class of src/Invoices/Domain extends AggregateRoot",
    ),
    (
        ENTITY,
        ["final class", "abstract class"],
        "No class of src/Invoices/Domain extends AggregateRoot",
    ),
    (
        ENTITY,
        ["final class", "final clas"],
        "Cannot read src/Invoices/Domain/Invoice.php",
    ),
    (
        ENTITY,
        ["return new self(", "return new self(("],
        "Cannot read src/Invoices/Domain/Invoice.php",
    ),
    (
        REPOSITORY,
        ["interface", "interfac"],
        "Cannot read src/Invoices/Domain/InvoiceRepository.php",
    ),
    (
        REPOSITORY,
        ["InvoiceId $id, OwnerId $ownerId", "OwnerId $ownerId"],
        "needs InvoiceRepository",
    ),
    (
        ROUTES,
        ["/v1/invoices/{", "/v1/orders/{orderId}/invoices/{"],
        "have no address like /v1/invoices/{invoiceId}",
    ),
    (
        VIEW,
        ["public InvoiceId $id", "public InvoiceId"],
        "Cannot read src/Invoices/Application/InvoiceView.php",
    ),
    (
        ROUTES,
        ["{invoiceId}", "{id}"],
        "have no address like /v1/invoices/{invoiceId}",
    ),
    (
        ROUTES,
        ["use Orbel", "return;\nuse Orbel"],
        "an end without return, exit or ?>",
    ),
    (
        ROUTES,
        ["Route::post(", "Route::post(("],
        "Cannot read src/Invoices/EntryPoints/InvoiceRoutes.php",
    ),
];

#[test]
fn refuses_a_domain_where_a_part_is_missing() {
    for (file, texts, reason) in MISSING_PARTS {
        let project = project_with_invoices();
        change(&project, file, texts);

        let (code, answer) = refused(&project, "CancelInvoice");

        assert_eq!(code, 1, "{answer}");
        assert!(answer.contains(reason), "{answer}");
    }
}

#[test]
fn refuses_a_second_file_of_routes() {
    let project = project_with_invoices();
    project.write("src/Invoices/EntryPoints/BillRoutes.php", "<?php\n");

    let (code, answer) = refused(&project, "CancelInvoice");

    assert_eq!(code, 1);
    assert!(
        answer.contains("has 2 files that end with Routes.php"),
        "{answer}"
    );
}

#[test]
fn refuses_a_domain_that_is_not_there() {
    let project = project_with_invoices();

    for domain in ["Bills", "../src/Invoices", "invoices"] {
        let (code, answer) = make(&project, &["action", "PayBill", "--domain", domain]);

        assert_eq!(code, 1, "{answer}");
        assert!(
            answer.contains(&format!("There is no src/{domain}/Domain")),
            "{answer}"
        );
    }
}

#[test]
fn never_takes_another_aggregate_for_the_one_that_it_cannot_read() {
    let project = project_with_invoices();
    add_aggregate(&project, "Payment", "/v1/payments/{paymentId}");

    for (name, action) in [
        ("InvoicePayment", "RefundInvoicePayment"),
        ("Receipt", "SendReminder"),
    ] {
        let file = format!("src/Invoices/Domain/{name}.php");
        project.write(&file, "<?php\nfinal clas X {}\n");

        let (code, answer) = refused(&project, action);

        assert_eq!(code, 1);
        assert!(answer.contains("Cannot read src/"), "{answer}");
    }
}

#[test]
fn never_chooses_when_two_addresses_show_the_same_thing() {
    let project = project_with_invoices();
    change(&project, ROUTES, ["/v1/invoices", "/v1/bills"]);
    add_address(&project, "/v1/receipts/{invoiceId}");

    let (code, answer) = refused(&project, "CancelInvoice");

    assert_eq!(code, 1);
    assert!(answer.contains("both show one Invoice"), "{answer}");
}
