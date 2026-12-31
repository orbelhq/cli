use std::fs;
use std::os::unix::fs::symlink;

use super::{
    ACTION, ENTITY, ROUTES, TEST, add_payments, change, make, make_action, project_with_invoices,
};
use crate::sandbox::Sandbox;

/// The file, what changes in it, and the reason that the person reads.
const MISSING_PARTS: [(&str, [&str; 2], &str); 7] = [
    (
        "src/Invoices/Domain/InvoiceRepository.php",
        ["InvoiceId $id, OwnerId $ownerId", "InvoiceId $id"],
        "needs InvoiceRepository, with get(InvoiceId $id, OwnerId $ownerId)",
    ),
    (
        "src/Invoices/Domain/InvoiceRepository.php",
        ["function save(", "function keep("],
        "and save(Invoice $invoice)",
    ),
    (
        "src/Invoices/Application/InvoiceView.php",
        ["class InvoiceView", "class InvoiceSummary"],
        "needs InvoiceView in src/Invoices/Application",
    ),
    (
        ENTITY,
        [" extends AggregateRoot", ""],
        "No class of src/Invoices/Domain extends AggregateRoot",
    ),
    (
        ROUTES,
        ["{invoiceId}", "{id}"],
        "has no address like /v1/invoices/{invoiceId}",
    ),
    (
        ROUTES,
        ["use Orbel", "return;\nuse Orbel"],
        "cannot add a line at the end",
    ),
    (
        ENTITY,
        ["final class", "final clas"],
        "Cannot read src/Invoices/Domain/Invoice.php",
    ),
];

/// Runs the command, which must leave the project as it was.
fn refused(project: &Sandbox, name: &str) -> (i32, String) {
    let files = [ENTITY, ROUTES];
    let before = files.map(|file| project.read(file));

    let (code, answer) = make_action(project, name);

    assert_ne!(code, 0, "{name} is accepted");
    assert_eq!(files.map(|file| project.read(file)), before, "{name}");
    assert!(
        !project
            .path(&format!("src/Invoices/Application/{name}Input.php"))
            .exists()
    );

    (code, answer)
}

#[test]
fn refuses_a_name_that_cannot_work() {
    let project = project_with_invoices();

    for (name, reason) in [
        ("cancelInvoice", "\"cancelInvoice\" cannot be a name here"),
        (
            "Invoice",
            "Invoice does not say what happens. Begin with a verb",
        ),
        ("UpdateInvoice", "An address never says \"update\""),
        ("DeleteInvoice", "An address never says \"delete\""),
        ("SearchInvoice", "An address never says \"search\""),
        ("HelperInvoice", "The word Helper does not say what happens"),
        ("Echo", "PHP keeps the word Echo for itself"),
        ("Caller", "another class named Caller"),
    ] {
        let (code, answer) = refused(&project, name);

        assert_eq!(code, 2, "{name}: {answer}");
        assert!(answer.contains(reason), "{name}: {answer}");
    }
}

#[test]
fn refuses_what_the_project_already_has() {
    let project = project_with_invoices();
    change(
        &project,
        ENTITY,
        [
            "    public static",
            "    public function pay() {}\n\n    public static",
        ],
    );
    let address = "Route::post('/v1/invoices/{invoiceId}/send', Send::class);\n";
    project.write(ROUTES, &(project.read(ROUTES) + address));
    project.write("src/Orders/Application/CloseInvoice.php", "<?php\n");
    project.write("tests/Invoices/EntryPoints/SignInvoiceTest.php", "mine");

    for (name, reason) in [
        ("PayInvoice", "Invoice already has the method pay()"),
        ("RecordInvoice", "Invoice already has the method record()"),
        (
            "SendInvoice",
            "already has POST /v1/invoices/{invoiceId}/send",
        ),
        ("CloseInvoice", "in src/Orders/Application/CloseInvoice.php"),
        ("SignInvoice", "SignInvoiceTest.php is already there"),
        ("InvoiceId", "in src/Invoices/Domain/InvoiceId.php"),
        ("Route", "already uses another class named Route"),
    ] {
        let (code, answer) = refused(&project, name);

        assert_eq!(code, 1, "{name}: {answer}");
        assert!(answer.contains(reason), "{name}: {answer}");
    }
}

#[test]
fn refuses_a_second_run() {
    let project = project_with_invoices();
    make_action(&project, "CancelInvoice");
    let before = [ACTION, ENTITY, ROUTES, TEST].map(|file| project.read(file));

    let (code, answer) = make_action(&project, "CancelInvoice");

    assert_eq!(code, 1);
    assert!(
        answer.contains("The project already has CancelInvoice"),
        "{answer}"
    );
    assert_eq!(
        [ACTION, ENTITY, ROUTES, TEST].map(|file| project.read(file)),
        before
    );
}

#[test]
fn asks_which_aggregate_changes() {
    let project = project_with_invoices();
    add_payments(&project);

    let (code, answer) = refused(&project, "SendReminder");

    assert_eq!(code, 1);
    assert!(
        answer.contains("Invoices holds Invoice and InvoicePayment"),
        "{answer}"
    );
    assert!(
        answer.contains("orbel make action CancelInvoice --domain Invoices"),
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
    assert!(answer.contains("needs one file of routes"), "{answer}");
}

#[test]
fn never_follows_a_link() {
    let project = project_with_invoices();
    let outside = project.path("elsewhere.php");
    fs::rename(project.path(ENTITY), &outside).unwrap();
    symlink(&outside, project.path(ENTITY)).unwrap();

    let (code, answer) = refused(&project, "CancelInvoice");

    assert_eq!(code, 1);
    assert!(
        answer.contains(&format!("{ENTITY} goes through a link")),
        "{answer}"
    );
}
