use std::fs;
use std::os::unix::fs::symlink;

use super::{
    ACTION, ENTITY, ROUTES, TEST, add_aggregate, change, make_action, project_with_invoices,
};
use crate::sandbox::Sandbox;

/// Runs the command, which must leave the project as it was.
pub(super) fn refused(project: &Sandbox, name: &str) -> (i32, String) {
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

fn project_with_other_actions() -> Sandbox {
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
    project.write("src/Orders/Application/OpenInvoiceInput.php", "<?php\n");
    project.write("tests/Invoices/EntryPoints/SignInvoiceTest.php", "mine");

    project
}

#[test]
fn refuses_what_the_project_already_has() {
    let project = project_with_other_actions();

    for (name, reason) in [
        ("PayInvoice", "Invoice already has the method pay()"),
        ("RecordInvoice", "Invoice already has the method record()"),
        (
            "SendInvoice",
            "already has POST /v1/invoices/{invoiceId}/send",
        ),
        ("CloseInvoice", "in src/Orders/Application/CloseInvoice.php"),
        ("OpenInvoice", "already has OpenInvoiceInput"),
        ("RecordedeventsInvoice", "the method recordedevents()"),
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
    add_aggregate(&project, "Payment", "/v1/payments/{paymentId}");

    let (code, answer) = refused(&project, "SendReminder");

    assert_eq!(code, 1);
    assert!(
        answer.contains("Invoices holds Invoice and Payment"),
        "{answer}"
    );
    assert!(
        answer.contains("orbel make action CancelInvoice --domain Invoices"),
        "{answer}"
    );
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

#[test]
fn never_hides_a_method_of_a_trait() {
    for (uses, reason) in [
        ("Cancels", "already has the method cancel()"),
        ("Closes", "already has the method cancel()"),
        (
            "Elsewhere",
            "uses the trait App\\Invoices\\Domain\\Elsewhere",
        ),
    ] {
        let project = project_with_invoices();
        let names = "<?php\nnamespace App\\Invoices\\Domain;\n";
        let cancels = "trait Cancels\n{\n    use Closes;\n    function cancel() {}\n}\n";
        let closes = "trait Closes\n{\n    use Cancels;\n}\n";
        project.write(
            "src/Invoices/Domain/Cancels.php",
            &(names.to_owned() + cancels),
        );
        project.write(
            "src/Invoices/Domain/Closes.php",
            &(names.to_owned() + closes),
        );
        let with_trait = format!("{{\n    use {uses};\n\n    private");
        change(&project, ENTITY, ["{\n    private", &with_trait]);

        let (code, answer) = refused(&project, "CancelInvoice");

        assert_eq!(code, 1);
        assert!(answer.contains(reason), "{answer}");
    }
}

#[test]
fn never_writes_through_a_linked_folder() {
    let project = project_with_invoices();
    let outside = project.path("elsewhere");
    fs::rename(project.path("tests"), &outside).unwrap();
    symlink(&outside, project.path("tests")).unwrap();

    let (code, answer) = refused(&project, "CancelInvoice");

    assert_eq!(code, 1);
    assert!(
        answer.contains(&format!("{TEST} goes through a link")),
        "{answer}"
    );
}
