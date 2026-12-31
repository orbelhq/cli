mod missing_parts;
mod names;
mod refusals;

use std::fs;
use std::os::unix::fs::PermissionsExt;

use super::{make, make_domain, project};
use crate::sandbox::{Sandbox, text};

const ENTITY: &str = "src/Invoices/Domain/Invoice.php";
const ROUTES: &str = "src/Invoices/EntryPoints/InvoiceRoutes.php";
const ACTION: &str = "src/Invoices/Application/CancelInvoice.php";
const INPUT: &str = "src/Invoices/Application/CancelInvoiceInput.php";
const TEST: &str = "tests/Invoices/EntryPoints/CancelInvoiceTest.php";

fn project_with_invoices() -> Sandbox {
    let project = project();
    let (code, answer) = make_domain(&project, &["Invoice"]);
    assert_eq!(code, 0, "{answer}");

    project
}

fn make_action(project: &Sandbox, name: &str) -> (i32, String) {
    make(project, &["action", name, "--domain", "Invoices"])
}

fn change(project: &Sandbox, file: &str, texts: [&str; 2]) {
    let [old, new] = texts;
    let text = project.read(file);
    assert!(text.contains(old), "{file} does not have {old}");

    project.write(file, &text.replace(old, new));
}

/// A second aggregate, with what its action needs.
fn add_aggregate(project: &Sandbox, name: &str, address: &str) {
    for file in [
        "Domain/{}.php",
        "Domain/{}Repository.php",
        "Application/{}View.php",
    ] {
        let place = |name| format!("src/Invoices/{}", file.replace("{}", name));
        let text = project.read(&place("Invoice"));
        let text = ["Id", " ", "View", "Repository"]
            .iter()
            .fold(text, |text, end| {
                text.replace(&format!("Invoice{end}"), &format!("{name}{end}"))
            });

        project.write(&place(name), &text);
    }
    add_address(project, address);
}

fn add_address(project: &Sandbox, address: &str) {
    let line = format!("Route::get('{address}', InvoiceQueries::class);\n");

    project.write(ROUTES, &(project.read(ROUTES) + &line));
}

#[test]
fn writes_the_action_and_its_input() {
    let project = project_with_invoices();

    let (code, answer) = make_action(&project, "CancelInvoice");

    assert_eq!(code, 0, "{answer}");
    let action = project.read(ACTION);
    for line in [
        "use App\\Invoices\\Domain\\InvoiceId;\nuse App\\Invoices\\Domain\\InvoiceRepository;\n",
        "use App\\Invoices\\Domain\\OwnerId;\nuse Orbel\\Application\\Caller;\n\nfinal readonly",
        "public function __construct(private InvoiceRepository $invoices) {}",
        "run(Caller $caller, InvoiceId $invoiceId, CancelInvoiceInput $input): InvoiceView",
        "$invoice = $this->invoices->get($invoiceId, new OwnerId($caller->id));",
        "$invoice->cancel();\n        $this->invoices->save($invoice);",
        "return InvoiceView::of($invoice);",
    ] {
        assert!(action.contains(line), "{line}");
    }
    assert!(
        project
            .read(INPUT)
            .ends_with("final class CancelInvoiceInput {}\n")
    );
}

#[test]
fn adds_a_method_that_refuses_to_run() {
    let project = project_with_invoices();
    let before = project.read(ENTITY);

    make_action(&project, "CancelInvoice");

    let method = "
    public function cancel(): void
    {
        throw new \\LogicException('Write what cancel changes in Invoice, and what it refuses.');
    }
}
";
    let start = before.strip_suffix("}\n").unwrap();
    assert_eq!(project.read(ENTITY), format!("{start}{method}"));
}

#[test]
fn adds_an_address_with_its_import() {
    let project = project_with_invoices();
    let before = project.read(ROUTES);

    make_action(&project, "CancelInvoice");

    let import = "use App\\Invoices\\Application\\CancelInvoice;\n";
    let route = "Route::post('/v1/invoices/{invoiceId}/cancel', CancelInvoice::class);\n";
    let next = "use App\\Invoices\\Application\\CreateInvoice;";
    assert_eq!(
        project.read(ROUTES),
        before.replace(next, &format!("{import}{next}")) + route
    );
}

#[test]
fn adds_two_tests_that_fail() {
    let project = project_with_invoices();

    make_action(&project, "CancelInvoice");

    let test = project.read(TEST);
    assert!(test.contains("final class CancelInvoiceTest extends TestCase"));
    assert_eq!(test.matches("self::fail('Write this test: ").count(), 2);
    assert!(test.contains("POST /v1/invoices/{invoiceId}/cancel, and receives 404."));
}

#[test]
fn says_what_is_written_and_what_remains() {
    let project = project_with_invoices();

    let (_, answer) = make_action(&project, "CancelInvoice");

    assert_eq!(
        answer,
        format!(
            "{ACTION} and CancelInvoiceInput.php are written.\n\
             {ENTITY} has a new method: cancel(). It refuses to run until you write it.\n\
             {ROUTES} has a new line: \
             Route::post('/v1/invoices/{{invoiceId}}/cancel', CancelInvoice::class);\n\
             {TEST} has two tests for you to write.\n\
             Only its owner can run it: OwnerId is the id of the signed in user.\n\
             If the client sends no field, delete CancelInvoiceInput.php, and $input from \
             CancelInvoice.php.\n"
        )
    );
}

#[test]
fn check_refuses_nothing_in_the_new_action() {
    let project = project_with_invoices();
    make_action(&project, "CancelInvoice");

    let output = project.orbel(&["check"]).output().unwrap();

    let refusals = text(&output.stderr);
    assert!(!refusals.contains("src/Invoices"), "{refusals}");
}

#[test]
fn works_beside_an_unfinished_file() {
    let project = project_with_invoices();
    for layer in ["Domain", "Application", "Infrastructure"] {
        project.write(&format!("src/Invoices/{layer}/Draft.php"), "<?php\nclass\n");
    }

    let sql = project.path("src/Invoices/Infrastructure/Latin.php");
    fs::write(sql, b"<?php\n// \xe9\n").unwrap();

    let (code, answer) = make_action(&project, "CancelInvoice");

    assert_eq!(code, 0, "{answer}");
}

#[test]
fn keeps_the_permissions_of_the_files_that_it_changes() {
    let project = project_with_invoices();
    let entity = project.path(ENTITY);
    fs::set_permissions(&entity, fs::Permissions::from_mode(0o600)).unwrap();

    make_action(&project, "CancelInvoice");

    let mode = fs::metadata(entity).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
}
