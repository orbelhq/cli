use std::fs;

use crate::make::invoices::{
    self, CONTRACT, ENTITY, MissingPart, ROUTES, SQL, add_address, assert_already_there,
    assert_refused_without, change, project_with_invoices,
};
use crate::sandbox::Sandbox;

const MISSING_PARTS: [MissingPart; 5] = [
    (
        ENTITY,
        ["final class", "final clas"],
        "Cannot read src/Invoices/Domain/Invoice.php",
    ),
    (
        SQL,
        ["final readonly", "final readonl"],
        "Cannot read src/Invoices/Infrastructure/",
    ),
    (
        CONTRACT,
        ["interface InvoiceQueries", "interface Reads"],
        "cannot add a method to",
    ),
    (
        SQL,
        ["use Orbel\\Application\\Caller;", "use App\\Caller;"],
        "cannot add a method to",
    ),
    (
        ROUTES,
        ["{invoiceId}", "{id}"],
        "have no address like /v1/invoices/{invoiceId}",
    ),
];

fn refused(project: &Sandbox, name: &str) -> (i32, String) {
    invoices::refused(project, &["query", name])
}

#[test]
fn refuses_a_name_that_says_nothing() {
    let project = project_with_invoices();

    for name in [
        "getInvoice",
        "getHistory",
        "getInvoicehistory",
        "GetInvoiceHistory",
        "showInvoiceHistory",
        "listInvoices",
        "listInvoicePayments",
        "listMyinvoices",
    ] {
        let (code, answer) = refused(&project, name);

        assert_eq!(code, 2, "{name}: {answer}");
        assert!(
            answer.contains(
                "write it like getInvoiceHistory. For a list, write it like listNewInvoices."
            ),
            "{name}: {answer}"
        );
    }
    let (code, answer) = refused(&project, "getInvoiceData");
    assert_eq!(code, 2, "{answer}");
    assert!(
        answer.contains("The word Data does not say what to read"),
        "{answer}"
    );
}

fn project_with_other_files() -> Sandbox {
    let project = project_with_invoices();
    add_address(&project, "/v1/invoices/{invoiceId}/notes");
    project.write("src/Invoices/Application/InvoiceOwnerView.php", "<?php\n");
    project.write(
        "tests/Invoices/EntryPoints/ListLateInvoicesTest.php",
        "mine",
    );
    change(
        &project,
        CONTRACT,
        [
            "    public function getInvoice(",
            "    public function getInvoicePlace();\n\n    public function getInvoice(",
        ],
    );

    project
}

#[test]
fn refuses_what_the_project_already_has() {
    let project = project_with_other_files();

    assert_already_there(
        &project,
        "query",
        &[
            (
                "getInvoiceNotes",
                "already has GET /v1/invoices/{invoiceId}/notes",
            ),
            ("getInvoiceOwner", "InvoiceOwnerView.php is already there"),
            (
                "getInvoicePlace",
                "InvoiceQueries already has the method getInvoicePlace()",
            ),
            (
                "listLateInvoices",
                "ListLateInvoicesTest.php is already there",
            ),
        ],
    );
}

#[test]
fn refuses_a_domain_where_a_part_is_missing() {
    assert_refused_without(&MISSING_PARTS, &["query", "getInvoiceHistory"]);
}

#[test]
fn says_which_file_is_missing() {
    let project = project_with_invoices();
    let id = "src/Invoices/Domain/InvoiceId.php";
    fs::remove_file(project.path(id)).unwrap();

    let (code, answer) = refused(&project, "getInvoiceHistory");

    assert_eq!(code, 1);
    assert!(
        answer.contains("The method needs InvoiceId in src/Invoices."),
        "{answer}"
    );
}
