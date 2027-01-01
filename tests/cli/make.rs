mod action;
mod event;
mod imports;
mod invoices;
mod query;
mod refusals;
mod rule;

use crate::sandbox::{CORRECT, Sandbox, text};

const SESSIONS: &str = "migrations/20260101_000000_create_user_sessions.sql";

const FILES: [(&str, &str); 11] = [
    (
        "Domain/Invoice.php",
        "final class Invoice extends AggregateRoot",
    ),
    ("Domain/InvoiceId.php", "InvoiceId extends Identifier"),
    ("Domain/OwnerId.php", "OwnerId extends Identifier"),
    (
        "Domain/InvoiceRepository.php",
        "interface InvoiceRepository",
    ),
    (
        "Application/CreateInvoice.php",
        "Invoice::create(InvoiceId::new()",
    ),
    (
        "Application/CreateInvoiceInput.php",
        "final class CreateInvoiceInput",
    ),
    ("Application/InvoiceView.php", "InvoiceView extends View"),
    ("Application/InvoiceQueries.php", "function listInvoices("),
    (
        "Infrastructure/SqlInvoiceRepository.php",
        "save('invoices', $invoice)",
    ),
    ("Infrastructure/SqlInvoiceQueries.php", "WHERE owner_id = ?"),
    (
        "EntryPoints/InvoiceRoutes.php",
        "Route::get('/v1/invoices/{invoiceId}'",
    ),
];

fn project() -> Sandbox {
    let project = Sandbox::with_program("4.0.0", "");
    project.write(SESSIONS, "CREATE TABLE user_sessions (id INT);\n");

    project
}

/// The exit code, then what the command says.
fn make(project: &Sandbox, words: &[&str]) -> (i32, String) {
    let output = project
        .orbel(&[&["make"], words].concat())
        .output()
        .unwrap();

    (
        output.status.code().unwrap(),
        text(&output.stdout) + &text(&output.stderr),
    )
}

fn make_domain(project: &Sandbox, words: &[&str]) -> (i32, String) {
    make(project, &[&["domain"], words].concat())
}

fn migration_of(project: &Sandbox, table: &str) -> String {
    let end = format!("_create_{table}.sql");
    let names = project.migrations();
    let name = names.iter().find(|name| name.ends_with(&end)).unwrap();

    project.read(&format!("migrations/{name}"))
}

#[test]
fn writes_each_file_of_the_domain_in_its_place() {
    let project = project();

    let (code, answer) = make_domain(&project, &["Invoice"]);

    assert_eq!(code, 0, "{answer}");
    for (file, content) in FILES {
        assert!(
            project
                .read(&format!("src/Invoices/{file}"))
                .contains(content),
            "{file}"
        );
    }
    let test = project.read("tests/Invoices/EntryPoints/InvoiceRoutesTest.php");
    for assertion in [
        "assertSame(404, $api->as('tom')->get(\"/v1/invoices/$id\")->status);",
        "assertCount(1, $api->as('ada')->get('/v1/invoices')->body['items']);",
        "assertSame([], $api->as('tom')->get('/v1/invoices')->body['items']);",
    ] {
        assert!(test.contains(assertion), "{assertion}");
    }
}

#[test]
fn gives_each_thing_to_its_owner_only() {
    let project = project();
    make_domain(&project, &["Invoice"]);

    let queries = project.read("src/Invoices/Infrastructure/SqlInvoiceQueries.php");
    for read in [
        "'FROM invoices WHERE id = ? AND owner_id = ?', $invoiceId, $caller->id);",
        "'FROM invoices WHERE owner_id = ? ORDER BY id', $caller->id);",
    ] {
        assert!(queries.contains(read), "{read}");
    }
    let repository = project.read("src/Invoices/Infrastructure/SqlInvoiceRepository.php");
    assert!(repository.contains("'FROM invoices WHERE id = ? AND owner_id = ?', $id, $ownerId);"));
}

#[test]
fn opens_three_addresses_for_signed_in_users() {
    let project = project();
    make_domain(&project, &["Invoice"]);

    let routes = project.read("src/Invoices/EntryPoints/InvoiceRoutes.php");

    assert!(routes.ends_with(
        "\nRoute::post('/v1/invoices', CreateInvoice::class, 201);\n\
         Route::get('/v1/invoices', InvoiceQueries::class, 'listInvoices');\n\
         Route::get('/v1/invoices/{invoiceId}', InvoiceQueries::class, 'getInvoice');\n"
    ));
}

#[test]
fn creates_the_table_that_the_aggregate_needs() {
    let project = project();
    make_domain(&project, &["Invoice"]);

    assert_eq!(
        migration_of(&project, "invoices"),
        "CREATE TABLE invoices (\n  id VARCHAR(255) PRIMARY KEY,\n  \
         owner_id VARCHAR(255) NOT NULL,\n  version BIGINT NOT NULL\n);\n\
         CREATE INDEX invoices_owner ON invoices (owner_id, id);\n"
    );
}

#[test]
fn check_accepts_the_new_domain() {
    let project = project();
    make_domain(&project, &["Invoice"]);
    let mine = "<?php\n\nnamespace App\\Orders\\Domain;\n\nfinal class Order {}\n";
    project.write("src/Orders/Domain/Order.php", mine);

    let output = project.orbel(&["check"]).output().unwrap();

    assert_eq!(
        text(&output.stdout),
        format!("{CORRECT}check: OK\n"),
        "{}",
        text(&output.stderr)
    );
}

#[test]
fn writes_a_name_of_two_words_as_each_place_wants_it() {
    let project = project();

    make_domain(&project, &["OrderItem"]);

    let routes = project.read("src/OrderItems/EntryPoints/OrderItemRoutes.php");
    assert!(routes.contains("'/v1/order-items/{orderItemId}'"));
    assert!(migration_of(&project, "order_items").contains("order_items_owner ON order_items"));
}

#[test]
fn uses_the_plural_that_the_person_gives() {
    let project = project();

    let (code, _) = make_domain(&project, &["Person", "--plural", "People"]);

    assert_eq!(code, 0);
    let routes = project.read("src/People/EntryPoints/PersonRoutes.php");
    assert!(routes.contains("Route::get('/v1/people', PersonQueries::class, 'listPeople')"));
}

#[test]
fn a_second_domain_leaves_the_first_one_as_it_is() {
    let project = project();
    make_domain(&project, &["Invoice"]);
    project.write("src/Invoices/Domain/Invoice.php", "<?php // Mine.");

    let (code, _) = make_domain(&project, &["Customer"]);

    assert_eq!(code, 0);
    assert_eq!(
        project.read("src/Invoices/Domain/Invoice.php"),
        "<?php // Mine."
    );
}

#[test]
fn says_nothing_of_the_sign_in_when_another_service_has_the_accounts() {
    let project = Sandbox::with_program("4.0.0", "");
    project.write("src/Users/EntryPoints/OutsideAccounts.php", "<?php");

    let (code, answer) = make_domain(&project, &["Invoice"]);

    assert_eq!(code, 0);
    assert!(!answer.contains("orbel add auth"), "{answer}");
}

#[test]
fn makes_the_domain_of_the_users_when_another_service_has_their_accounts() {
    let project = Sandbox::with_program("4.0.0", "");
    project.write("src/Orders/EntryPoints/OutsideAccounts.php", "<?php");

    let (code, answer) = make_domain(&project, &["User"]);

    assert_eq!(code, 0, "{answer}");
    assert!(project.path("src/Users/Domain/User.php").exists());
}

#[test]
fn says_how_to_sign_in_only_when_nobody_can() {
    let project = project();
    let (_, answer) = make_domain(&project, &["Invoice"]);
    assert!(!answer.contains("orbel add auth"));

    let empty = Sandbox::with_program("4.0.0", "");
    let (code, answer) = make_domain(&empty, &["Invoice"]);

    assert_eq!(code, 0);
    assert!(answer.ends_with("nobody can sign in yet. Run: orbel add auth\n"));
}
