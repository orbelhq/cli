use std::fs;

use super::invoices::{
    self, ENTITY, add_aggregate, assert_check_accepts, change, project_with_invoices,
};
use super::make;
use crate::sandbox::Sandbox;

const EVENT: &str = "src/Invoices/Domain/Events/InvoiceCancelled.php";

fn make_event(project: &Sandbox, name: &str) -> (i32, String) {
    make(project, &["event", name, "--domain", "Invoices"])
}

#[test]
fn writes_the_event_with_its_identifier() {
    let project = project_with_invoices();
    let entity = project.read(ENTITY);

    let (code, answer) = make_event(&project, "InvoiceCancelled");

    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        project.read(EVENT),
        "<?php\n\ndeclare(strict_types=1);\n\nnamespace App\\Invoices\\Domain\\Events;\n\n\
         use App\\Invoices\\Domain\\InvoiceId;\n\nfinal readonly class InvoiceCancelled\n{\n    \
         public function __construct(\n        public InvoiceId $invoiceId,\n    ) {}\n}\n"
    );
    assert_eq!(project.read(ENTITY), entity);
    project.write(
        "src/Invoices/EntryPoints/InvoiceListeners.php",
        "<?php Orbel\\Jobs\\Listen::to('InvoiceCancelled', 'Any');",
    );
    assert_check_accepts(&project);
}

#[test]
fn says_who_records_the_event_and_who_listens_to_it() {
    let project = project_with_invoices();

    let (_, answer) = make_event(&project, "InvoiceCancelled");

    assert_eq!(
        answer,
        format!(
            "{EVENT} is written. Add what was true at that moment, like a price, but no personal \
             data.\n\
             In {ENTITY}, add: use App\\Invoices\\Domain\\Events\\InvoiceCancelled;\n\
             Then record it in the method that makes the change: $this->record(new \
             InvoiceCancelled($this->id));\n\
             An action must listen to it, or the API does not start. Write in \
             src/<Domain>/EntryPoints/<Name>Listeners.php: Listen::to('InvoiceCancelled', \
             <Action>::class);\n"
        )
    );
}

#[test]
fn reads_the_longest_name() {
    let project = project_with_invoices();
    add_aggregate(&project, "InvoicePayment", "/v1/payments");
    let id = "src/Invoices/Domain/InvoiceId.php";
    let text = project.read(id).replace("InvoiceId", "InvoicePaymentId");
    project.write("src/Invoices/Domain/InvoicePaymentId.php", &text);

    let (code, answer) = make_event(&project, "InvoicePaymentReceived");

    assert_eq!(code, 0, "{answer}");
    let event = project.read("src/Invoices/Domain/Events/InvoicePaymentReceived.php");
    assert!(event.contains("public InvoicePaymentId $invoicePaymentId,"));
    assert!(
        answer.contains("In src/Invoices/Domain/InvoicePayment.php, add:"),
        "{answer}"
    );
    let (_, answer) = make_event(&project, "InvoicePayment");
    assert!(answer.contains("like InvoicePaymentCancelled."), "{answer}");
}

#[test]
fn refuses_a_name_that_is_not_the_one_of_an_event() {
    let project = project_with_invoices();

    for name in [
        "Invoice",
        "Cancelled",
        "invoiceCancelled",
        "Invoicecancelled",
        "../Invoice",
    ] {
        let (code, answer) = invoices::refused(&project, &["event", name]);

        assert_eq!(code, 2, "{name}: {answer}");
        assert!(
            answer.contains(&format!("\"{name}\" cannot be an event of Invoices.")),
            "{answer}"
        );
        assert!(answer.contains("like InvoiceCancelled."), "{answer}");
    }
    let (code, answer) = invoices::refused(&project, &["event", "InvoiceData"]);
    assert_eq!(code, 2, "{answer}");
    assert!(answer.contains("The word Data does not say what happened."));
}

#[test]
fn refuses_an_event_that_another_domain_already_has() {
    let project = project_with_invoices();
    let other = "src/Orders/Domain/Events/InvoiceCancelled.php";
    project.write(other, "<?php\n");

    let (code, answer) = invoices::refused(&project, &["event", "InvoiceCancelled"]);

    assert_eq!(code, 1, "{answer}");
    let reason = format!("The project already has InvoiceCancelled, in {other}");
    assert!(answer.contains(&reason), "{answer}");
}

#[test]
fn refuses_a_domain_where_a_part_is_missing() {
    let project = project_with_invoices();
    let id = "src/Invoices/Domain/InvoiceId.php";
    project.write(id, "<?php\nclass InvoiceId {\n");
    let (code, answer) = invoices::refused(&project, &["event", "InvoiceCancelled"]);
    assert_eq!(code, 1, "{answer}");
    assert!(answer.contains(&format!("Cannot read {id}")), "{answer}");

    fs::remove_file(project.path(id)).unwrap();
    let (code, answer) = invoices::refused(&project, &["event", "InvoiceCancelled"]);
    assert_eq!(code, 1, "{answer}");
    assert!(
        answer.contains("The event needs InvoiceId in src/Invoices."),
        "{answer}"
    );

    change(&project, ENTITY, [" extends AggregateRoot", ""]);
    let (code, answer) = invoices::refused(&project, &["event", "InvoiceCancelled"]);
    assert_eq!(code, 1, "{answer}");
    assert!(answer.contains("No class of src/Invoices/Domain extends AggregateRoot"));
}

#[test]
fn refuses_when_the_named_aggregate_cannot_be_read() {
    let project = project_with_invoices();
    let broken = "src/Invoices/Domain/InvoicePayment.php";
    project.write(broken, "<?php\nclass InvoicePayment {\n");

    for name in ["InvoicePaymentReceived", "PaymentReceived"] {
        let (code, answer) = invoices::refused(&project, &["event", name]);

        assert_eq!(code, 1, "{answer}");
        assert!(
            answer.contains(&format!("Cannot read {broken}")),
            "{answer}"
        );
    }
    let (code, answer) = make_event(&project, "InvoiceCancelled");
    assert_eq!(code, 0, "{answer}");
}

#[test]
fn does_not_count_the_folder_in_the_length_of_a_name() {
    let project = project_with_invoices();
    add_aggregate(&project, "InvoicePayment", "/v1/payments");
    let entity = project.read(ENTITY);
    fs::remove_file(project.path(ENTITY)).unwrap();
    project.write(
        "src/Invoices/Domain/WrittenByTheTeam/Invoice.php",
        &entity.replace("\\Domain;", "\\Domain\\WrittenByTheTeam;"),
    );

    let (_, answer) = make_event(&project, "InvoicePaymentReceived");

    assert!(
        answer.contains("The event needs InvoicePaymentId"),
        "{answer}"
    );
}
