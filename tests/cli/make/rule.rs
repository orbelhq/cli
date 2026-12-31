use super::invoices::{self, ENTITY, assert_check_accepts, project_with_invoices};
use super::make;
use crate::sandbox::Sandbox;

const SENTENCE: &str = "A paid invoice cannot be cancelled.";
const REFUSAL: &str = "src/Invoices/Domain/Errors/InvoiceAlreadyPaid.php";
const TEST: &str = "tests/Invoices/Domain/InvoiceAlreadyPaidTest.php";

fn make_rule(project: &Sandbox, sentence: &str, code: &str) -> (i32, String) {
    let words = ["rule", sentence, "--domain", "Invoices", "--code", code];

    make(project, &words)
}

/// Runs the command, which must write nothing.
fn refused(project: &Sandbox, sentence: &str, code: &str) -> (i32, String) {
    let (status, answer) = make_rule(project, sentence, code);

    assert_ne!(status, 0, "{sentence} {code} is accepted");
    assert!(!project.path("tests/Invoices/Domain").exists());

    (status, answer)
}

#[test]
fn writes_the_refusal_with_its_sentence() {
    let project = project_with_invoices();
    let entity = project.read(ENTITY);

    let (code, answer) = make_rule(&project, SENTENCE, "invoice_already_paid");

    assert_eq!(code, 0, "{answer}");
    assert_eq!(
        project.read(REFUSAL),
        format!(
            "<?php\n\ndeclare(strict_types=1);\n\nnamespace App\\Invoices\\Domain\\Errors;\n\n\
             use Orbel\\Domain\\Error\\Conflict;\n\n\
             final class InvoiceAlreadyPaid extends Conflict\n{{\n    \
             protected $message = '{SENTENCE}';\n}}\n"
        )
    );
    assert_eq!(project.read(ENTITY), entity);
    assert_check_accepts(&project);
}

#[test]
fn writes_one_test_that_accepts_and_one_that_refuses() {
    let project = project_with_invoices();

    make_rule(&project, SENTENCE, "invoice_already_paid");

    let test = project.read(TEST);
    assert!(test.contains("namespace App\\Tests\\Invoices\\Domain;"));
    assert!(test.contains("final class InvoiceAlreadyPaidTest extends TestCase"));
    for side in ["Accepts", "Rejects"] {
        let name = format!("public function testInvoiceAlreadyPaid{side}(): void");
        assert!(test.contains(&name), "{test}");
    }
    assert_eq!(test.matches("self::fail('Write this test: ").count(), 2);
}

#[test]
fn says_where_the_refusal_is_called() {
    let project = project_with_invoices();

    let (_, answer) = make_rule(&project, SENTENCE, "invoice_already_paid");

    assert_eq!(
        answer,
        format!(
            "{REFUSAL} is written. The client receives the status 409, with your sentence and the \
             code invoice_already_paid.\n\
             If the value sent is wrong by itself, extend Invalid, not Conflict: the status is \
             then 422.\n\
             In the class of src/Invoices/Domain that refuses, add: use \
             App\\Invoices\\Domain\\Errors\\InvoiceAlreadyPaid;\n\
             Then begin its method with: InvoiceAlreadyPaid::when(<what is refused>);\n\
             {TEST} has two tests for you to write.\n"
        )
    );
}

#[test]
fn keeps_each_letter_of_the_sentence() {
    let project = project_with_invoices();
    let sentence = r"It's {Refusal} in C:\, à 100 %.";

    let (code, answer) = make_rule(&project, sentence, "form2_not_sent");

    assert_eq!(code, 0, "{answer}");
    let refusal = project.read("src/Invoices/Domain/Errors/Form2NotSent.php");
    assert!(
        refusal.contains(r"$message = 'It\'s {Refusal} in C:\\, à 100 %.';"),
        "{refusal}"
    );
}

#[test]
fn refuses_what_cannot_be_a_code() {
    let project = project_with_invoices();

    for name in [
        "InvoiceAlreadyPaid",
        "invoice-already-paid",
        "Invoice_paid",
        "conflict",
        "invoice__paid",
        "invoice_paid_",
        "invoice_2_paid",
        "",
    ] {
        let (code, answer) = refused(&project, SENTENCE, name);

        assert_eq!(code, 2, "{name}: {answer}");
        let reason = format!("\"{name}\" cannot be the code of a rule.");
        assert!(answer.contains(&reason), "{answer}");
    }
    let (code, answer) = refused(&project, SENTENCE, "invoice_data");
    assert_eq!(code, 2, "{answer}");
    assert!(answer.contains("The word Data does not say what is refused."));
    let (code, answer) = refused(&project, SENTENCE, "read_only");
    assert_eq!(code, 2, "{answer}");
    assert!(answer.contains("PHP keeps the word ReadOnly for itself"));
}

#[test]
fn refuses_a_sentence_that_is_not_on_one_line() {
    let project = project_with_invoices();

    for sentence in ["", "  ", "A paid invoice\ncannot be cancelled."] {
        let (code, answer) = refused(&project, sentence, "invoice_already_paid");

        assert_eq!(code, 2, "{answer}");
        assert!(answer.contains("Write the rule in one sentence, on one line"));
    }
}

#[test]
fn refuses_a_rule_that_the_project_already_has() {
    let project = project_with_invoices();
    let other = "src/Orders/Domain/Errors/InvoiceAlreadyPaid.php";
    project.write(other, "<?php\n");

    let words = ["rule", SENTENCE, "--code", "invoice_already_paid"];
    let (code, _) = invoices::refused(&project, &words);
    assert_eq!(code, 2, "The options have one order");
    let (code, answer) = refused(&project, SENTENCE, "invoice_already_paid");

    assert_eq!(code, 1, "{answer}");
    let reason = format!("The project already has InvoiceAlreadyPaid, in {other}");
    assert!(answer.contains(&reason), "{answer}");
}
