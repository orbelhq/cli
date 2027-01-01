use std::fs;

use super::{ACTION, make_action};
use crate::make::invoices::{
    ENTITY, ROUTES, add_address, add_aggregate, change, project_with_invoices,
};

#[test]
fn changes_the_aggregate_that_the_name_ends_with() {
    let project = project_with_invoices();
    add_aggregate(&project, "Payment", "/v1/payments/{paymentId}");
    let address = "/v1/invoice-payments/{invoicePaymentId}";
    add_aggregate(&project, "InvoicePayment", address);
    let others = [ENTITY, "src/Invoices/Domain/Payment.php"];
    let before = others.map(|file| project.read(file));

    let (code, answer) = make_action(&project, "RefundInvoicePayment");

    assert_eq!(code, 0, "{answer}");
    let payment = project.read("src/Invoices/Domain/InvoicePayment.php");
    let action = project.read("src/Invoices/Application/RefundInvoicePayment.php");
    assert!(payment.contains("function refund()"));
    assert!(action.contains("private InvoicePaymentRepository $invoicePayments"));
    assert!(
        project
            .read(ROUTES)
            .contains(&format!("'{address}/refund'"))
    );
    assert_eq!(others.map(|file| project.read(file)), before);
}

#[test]
fn follows_the_names_of_the_project() {
    let project = project_with_invoices();
    let repository = "src/Invoices/Domain/InvoiceRepository.php";
    change(&project, repository, ["OwnerId $", "CustomerId $"]);

    let (code, answer) = make_action(&project, "CancelInvoice");

    assert_eq!(code, 0, "{answer}");
    let action = project.read(ACTION);
    assert!(action.contains("use App\\Invoices\\Domain\\CustomerId;"));
    assert!(action.contains("$this->invoices->get($invoiceId, new CustomerId($caller->id))"));
    assert!(answer.contains("CustomerId is the id of the signed in user"));
}

#[test]
fn imports_an_identifier_of_another_folder_in_order() {
    let project = project_with_invoices();
    let id = "src/Invoices/Domain/InvoiceId.php";
    let text = project.read(id);
    fs::remove_file(project.path(id)).unwrap();
    let text = text.replace("Invoices\\Domain;", "Invoices\\Domain\\Invoice;");
    project.write("src/Invoices/Domain/Invoice/InvoiceId.php", &text);
    let repository = "src/Invoices/Domain/InvoiceRepository.php";
    let import = "use App\\Invoices\\Domain\\Invoice\\InvoiceId;";
    let namespace = "namespace App\\Invoices\\Domain;\n";
    let with_import = format!("{namespace}\n{import}\n");
    change(&project, repository, [namespace, &with_import]);

    let (code, answer) = make_action(&project, "CancelInvoice");

    assert_eq!(code, 0, "{answer}");
    let next = "use App\\Invoices\\Domain\\InvoiceRepository;";
    assert!(project.read(ACTION).contains(&format!("{import}\n{next}")));
}

#[test]
fn imports_only_the_view_of_another_folder() {
    let project = project_with_invoices();
    let view = "src/Invoices/Application/InvoiceView.php";
    let text = project.read(view);
    make_action(&project, "CancelInvoice");
    assert!(
        !project
            .read(ACTION)
            .contains("use App\\Invoices\\Application")
    );

    fs::remove_file(project.path(view)).unwrap();
    let text = text.replace("Invoices\\Application;", "Invoices\\Application\\Views;");
    project.write("src/Invoices/Application/Views/InvoiceView.php", &text);
    make_action(&project, "SendInvoice");

    assert!(
        project
            .read("src/Invoices/Application/SendInvoice.php")
            .contains("use App\\Invoices\\Application\\Views\\InvoiceView;\n")
    );
}

#[test]
fn follows_the_shortest_address_in_its_newest_version() {
    let project = project_with_invoices();
    change(&project, ROUTES, ["/v1/invoices", "/v10/3d-invoices"]);
    for address in [
        "/v9/3d-invoices/{invoiceId}",
        "/v2/orders/{orderId}/invoices/{invoiceId}",
        "/v11/admin/invoices/{invoiceId}",
    ] {
        add_address(&project, address);
    }
    let guide = "Route::get('/v1/x', X::class)->deprecated(guide: 'https://x.test/{invoiceId}');\n";
    project.write(ROUTES, &(project.read(ROUTES) + guide));

    let (code, answer) = make_action(&project, "CancelInvoice");

    assert_eq!(code, 0, "{answer}");
    assert!(
        project
            .read(ROUTES)
            .contains("'/v10/3d-invoices/{invoiceId}/cancel'")
    );
}

#[test]
fn keeps_the_whole_name_when_it_does_not_end_with_the_aggregate() {
    let project = project_with_invoices();

    let (code, answer) = make_action(&project, "SendInvoiceReminder");

    assert_eq!(code, 0, "{answer}");
    assert!(
        project
            .read(ROUTES)
            .contains("'/v1/invoices/{invoiceId}/send-invoice-reminder'")
    );
    assert!(
        project
            .read(ENTITY)
            .contains("function sendInvoiceReminder()")
    );
}

#[test]
fn accepts_an_address_that_only_shows_something() {
    let project = project_with_invoices();
    add_address(&project, "/v1/invoices/{invoiceId}/cancel");

    let (code, answer) = make_action(&project, "CancelInvoice");

    assert_eq!(code, 0, "{answer}");
}

#[test]
fn prefers_the_address_with_the_usual_name() {
    let project = project_with_invoices();
    add_address(&project, "/v2/old-invoices/{invoiceId}");

    let (code, answer) = make_action(&project, "CancelInvoice");

    assert_eq!(code, 0, "{answer}");
    assert!(
        project
            .read(ROUTES)
            .contains("'/v1/invoices/{invoiceId}/cancel'")
    );
}

#[test]
fn gives_the_repository_the_name_that_it_has_in_the_project() {
    let project = project_with_invoices();
    let create = "src/Invoices/Application/CreateInvoice.php";
    change(&project, create, ["$invoices", "$bills"]);

    make_action(&project, "CancelInvoice");

    assert!(
        project
            .read(ACTION)
            .contains("private InvoiceRepository $bills")
    );
}
