use super::make_query;
use crate::make::invoices::{self, CONTRACT, ROUTES, add_aggregate, change, project_with_invoices};
use crate::make::{make, make_domain, project};
use crate::sandbox::Sandbox;

fn project_with_draft_invoices() -> Sandbox {
    let project = project_with_invoices();
    add_aggregate(&project, "DraftInvoice", "/v1/other");

    project
}

#[test]
fn reads_the_longest_name() {
    let project = project_with_invoices();
    let address = "/v1/invoice-payments/{invoicePaymentId}";
    add_aggregate(&project, "InvoicePayment", address);
    for file in [
        "Domain/{}Id",
        "Application/{}Queries",
        "Infrastructure/Sql{}Queries",
    ] {
        let place = |name| format!("src/Invoices/{}.php", file.replace("{}", name));
        let text = project.read(&place("Invoice"));
        project.write(
            &place("InvoicePayment"),
            &text
                .replace("Invoice", "InvoicePayment")
                .replace("App\\InvoicePayments", "App\\Invoices"),
        );
    }
    let import = "use App\\Invoices\\Application\\InvoiceQueries;\n";
    let other = "use App\\Invoices\\Application\\InvoicePaymentQueries;\n";
    change(&project, ROUTES, [import, &format!("{other}{import}")]);
    let before = project.read(CONTRACT);

    let (code, answer) = make_query(&project, "getInvoicePaymentHistory");

    assert_eq!(code, 0, "{answer}");
    assert!(project.read(ROUTES).contains(&format!(
        "'{address}/history', InvoicePaymentQueries::class"
    )));
    assert_eq!(project.read(CONTRACT), before);
}

#[test]
fn never_writes_for_a_shorter_name() {
    let project = project_with_draft_invoices();

    let (code, answer) = invoices::refused(&project, &["query", "listNewDraftInvoices"]);

    assert_eq!(code, 1, "{answer}");
    assert!(
        answer.contains("no address like /v1/draft-invoices/{draftInvoiceId}"),
        "{answer}"
    );
}

#[test]
fn refuses_the_name_of_an_aggregate_alone() {
    let project = project_with_draft_invoices();
    add_aggregate(
        &project,
        "InvoicePayment",
        "/v1/invoice-payments/{invoicePaymentId}",
    );

    for (name, example) in [
        ("listDraftInvoices", "listNewDraftInvoices"),
        ("getInvoicePayment", "getInvoicePaymentHistory"),
    ] {
        let (code, answer) = invoices::refused(&project, &["query", name]);

        assert_eq!(code, 2, "{name}: {answer}");
        assert!(
            answer.contains(&format!("write it like {example}.")),
            "{answer}"
        );
    }
}

#[test]
fn refuses_when_a_longer_name_cannot_be_read() {
    let project = project_with_invoices();
    let broken = "src/Invoices/Domain/InvoicePayment.php";
    project.write(broken, "<?php\nclass InvoicePayment {\n");

    let (code, answer) = invoices::refused(&project, &["query", "getInvoicePaymentHistory"]);

    assert_eq!(code, 1, "{answer}");
    assert!(
        answer.contains(&format!("Cannot read {broken}")),
        "{answer}"
    );
}

#[test]
fn finds_a_file_that_cannot_be_read_by_its_plural() {
    let project = project();
    make_domain(&project, &["Company"]);
    let broken = "src/Companies/Domain/ParentCompany.php";
    project.write(broken, "<?php\nclass ParentCompany {\n");

    let words = ["query", "listNewParentCompanies", "--domain", "Companies"];
    let (code, answer) = make(&project, &words);

    assert_eq!(code, 1, "{answer}");
    assert!(
        answer.contains(&format!("Cannot read {broken}")),
        "{answer}"
    );
}

#[test]
fn says_which_file_cannot_be_read_when_no_name_fits() {
    let project = project_with_invoices();
    change(&project, ROUTES, ["/v1/invoices", "/v1/bills"]);
    change(&project, invoices::ENTITY, ["final class", "final clas"]);

    let (code, answer) = invoices::refused(&project, &["query", "listUnpaidBills"]);

    assert_eq!(code, 1, "{answer}");
    assert!(
        answer.contains("Cannot read src/Invoices/Domain/Invoice.php"),
        "{answer}"
    );
}
