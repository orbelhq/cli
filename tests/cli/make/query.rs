mod refusals;

use super::invoices::{
    CONTRACT, ROUTES, SQL, add_address, add_aggregate, assert_check_accepts, change,
    project_with_invoices,
};
use super::make;
use crate::sandbox::Sandbox;

const VIEW: &str = "src/Invoices/Application/InvoiceHistoryView.php";

fn make_query(project: &Sandbox, name: &str) -> (i32, String) {
    make(project, &["query", name, "--domain", "Invoices"])
}

/// What a file has now, without what it had before.
fn added(before: &str, after: &str) -> String {
    let start = before.strip_suffix("}\n").unwrap();

    after.strip_prefix(start).unwrap().to_owned()
}

#[test]
fn adds_what_is_shown_about_one_thing() {
    let project = project_with_invoices();
    let contract = project.read(CONTRACT);

    let (code, answer) = make_query(&project, "getInvoiceHistory");

    assert_eq!(code, 0, "{answer}");
    let head = "public function getInvoiceHistory(Caller $caller, InvoiceId $invoiceId): \
                InvoiceHistoryView";
    assert_eq!(
        added(&contract, &project.read(CONTRACT)),
        format!("\n    {head};\n}}\n")
    );
    let sql = project.read(SQL);
    assert!(sql.contains(&format!(
        "    #[Override]\n    {head}\n    {{\n        throw new"
    )));
    assert!(sql.contains("'Write what getInvoiceHistory reads, for the caller only.'"));
    assert!(sql.contains(
        "use App\\Invoices\\Application\\InvoiceHistoryView;\n\
         use App\\Invoices\\Application\\InvoiceQueries;"
    ));
    let view = project.read(VIEW);
    assert!(view.contains("use App\\Invoices\\Domain\\InvoiceId;"));
    assert!(view.contains("InvoiceHistoryView extends View"));
}

#[test]
fn adds_a_list_that_shows_the_same_view() {
    let project = project_with_invoices();
    let contract = project.read(CONTRACT);
    let sql = project.read(SQL);

    let (code, answer) = make_query(&project, "listUnpaidInvoices");

    assert_eq!(code, 0, "{answer}");
    let head = "public function listUnpaidInvoices(Caller $caller, PageRequest $page): Page";
    assert_eq!(
        added(&contract, &project.read(CONTRACT)),
        format!(
            "\n    /** @return Page<InvoiceView> */\n    #[ListOf(InvoiceView::class)]\n    \
             {head};\n}}\n"
        )
    );
    assert!(added(&sql, &project.read(SQL)).contains(&format!("    #[Override]\n    {head}\n")));
    assert!(
        !project
            .path("src/Invoices/Application/UnpaidInvoiceView.php")
            .exists()
    );
}

#[test]
fn adds_an_address_and_two_tests() {
    for (name, path, file) in [
        (
            "getInvoiceHistory",
            "/v1/invoices/{invoiceId}/history",
            "GetInvoiceHistoryTest",
        ),
        (
            "listUnpaidInvoices",
            "/v1/unpaid-invoices",
            "ListUnpaidInvoicesTest",
        ),
    ] {
        let project = project_with_invoices();
        let routes = project.read(ROUTES);

        make_query(&project, name);

        let line = format!("Route::get('{path}', InvoiceQueries::class, '{name}');\n");
        assert_eq!(project.read(ROUTES), routes + &line);
        let test = project.read(&format!("tests/Invoices/EntryPoints/{file}.php"));
        assert!(test.contains(&format!("final class {file} extends TestCase")));
        assert_eq!(
            test.matches(&format!("calls GET {path}, and receives "))
                .count(),
            2
        );
    }
}

#[test]
fn says_what_is_written_and_what_remains() {
    let project = project_with_invoices();

    let (_, answer) = make_query(&project, "getInvoiceHistory");

    assert_eq!(
        answer,
        format!(
            "{CONTRACT} and {SQL} have a new method: getInvoiceHistory(). It refuses to run until \
             you write its SQL.\n\
             {VIEW} is written. Add the fields that the client sees.\n\
             {ROUTES} has a new line: Route::get('/v1/invoices/{{invoiceId}}/history', \
             InvoiceQueries::class, 'getInvoiceHistory');\n\
             tests/Invoices/EntryPoints/GetInvoiceHistoryTest.php has two tests for you to \
             write.\n"
        )
    );
    let (_, answer) = make_query(&project, "listUnpaidInvoices");
    assert!(
        answer.contains("It shows each one with InvoiceView.\n"),
        "{answer}"
    );
}

#[test]
fn adds_only_the_imports_that_are_missing() {
    let project = project_with_invoices();
    let import = "use Orbel\\Application\\PageRequest;\n";
    change(&project, CONTRACT, [import, ""]);

    make_query(&project, "listUnpaidInvoices");

    for file in [CONTRACT, SQL] {
        assert_eq!(project.read(file).matches(import).count(), 1, "{file}");
    }
}

#[test]
fn check_refuses_nothing_in_the_new_methods() {
    let project = project_with_invoices();
    make_query(&project, "getInvoiceHistory");
    make_query(&project, "listUnpaidInvoices");

    assert_check_accepts(&project);
}

#[test]
fn follows_the_words_of_the_address() {
    let project = project_with_invoices();
    change(&project, ROUTES, ["/v1/invoices", "/v2/bills"]);

    let (code, answer) = make_query(&project, "listUnpaidBills");
    assert_eq!(code, 0, "{answer}");
    let (code, answer) = make_query(&project, "getInvoiceHistory");
    assert_eq!(code, 0, "{answer}");

    let routes = project.read(ROUTES);
    assert!(routes.contains("'/v2/unpaid-bills'"));
    assert!(routes.contains("'/v2/bills/{invoiceId}/history'"));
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
fn accepts_a_post_with_the_same_address() {
    let project = project_with_invoices();
    let line = "Route::post('/v1/unpaid-invoices', InvoiceQueries::class);\n";
    project.write(ROUTES, &(project.read(ROUTES) + line));
    add_address(&project, "/v1/x");

    let (code, answer) = make_query(&project, "listUnpaidInvoices");

    assert_eq!(code, 0, "{answer}");
}
