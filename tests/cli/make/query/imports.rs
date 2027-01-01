use super::make_query;
use crate::make::invoices::{CONTRACT, SQL, change, project_with_invoices};
use crate::sandbox::Sandbox;

fn project_without_imports() -> Sandbox {
    let project = project_with_invoices();
    let contract = "namespace App\\Invoices\\Application;\n\nuse A\\B;\n\n\
                    interface InvoiceQueries\n{\n}\n";
    let sql = "namespace App\\Invoices\\Infrastructure;\n\nuse A\\B;\n\n\
               class SqlInvoiceQueries\n{\n}\n";
    project.write(CONTRACT, &format!("<?php\n\n{contract}"));
    project.write(SQL, &format!("<?php\n\n{sql}"));

    project
}

fn assert_imports(project: &Sandbox, file: &str, classes: &[&str]) {
    let text = project.read(file);
    let imports: Vec<_> = text
        .lines()
        .filter_map(|line| line.strip_prefix("use ")?.strip_suffix(';'))
        .collect();

    assert_eq!(imports, classes, "{file}");
}

#[test]
fn imports_what_a_list_names() {
    let project = project_without_imports();
    let view = "src/Invoices/Application/InvoiceView.php";
    change(&project, view, ["\\Application;", "\\Application\\Shown;"]);
    let text = project.read(view);
    std::fs::remove_file(project.path(view)).unwrap();
    project.write("src/Invoices/Application/Shown/InvoiceView.php", &text);

    let (code, answer) = make_query(&project, "listUnpaidInvoices");

    assert_eq!(code, 0, "{answer}");
    let caller = "Orbel\\Application\\Caller";
    let page = "Orbel\\Application\\Page";
    let request = "Orbel\\Application\\PageRequest";
    let view = "App\\Invoices\\Application\\Shown\\InvoiceView";
    let list = "Orbel\\Domain\\ListOf";
    assert_imports(
        &project,
        CONTRACT,
        &["A\\B", view, caller, page, request, list],
    );
    assert_imports(&project, SQL, &["A\\B", caller, page, request, "Override"]);
}

#[test]
fn imports_what_one_thing_names() {
    let project = project_without_imports();

    let (code, answer) = make_query(&project, "getInvoiceHistory");

    assert_eq!(code, 0, "{answer}");
    let id = "App\\Invoices\\Domain\\InvoiceId";
    let view = "App\\Invoices\\Application\\InvoiceHistoryView";
    let caller = "Orbel\\Application\\Caller";
    assert_imports(&project, CONTRACT, &["A\\B", id, caller]);
    assert_imports(&project, SQL, &["A\\B", view, id, caller, "Override"]);
}

#[test]
fn refuses_a_file_where_another_class_has_the_name() {
    for import in [
        "use App\\Invoices\\Domain\\InvoiceId as Id;\nuse App\\Bill as InvoiceId;",
        "use App\\Bill as invoiceid;",
        "use App\\Bill as InvoiceHistoryView;",
    ] {
        let project = project_without_imports();
        change(&project, CONTRACT, ["use A\\B;", import]);

        let (code, answer) = make_query(&project, "getInvoiceHistory");

        assert_eq!(code, 1, "{import}: {answer}");
        assert!(answer.contains("cannot add a method to"), "{answer}");
    }
}

#[test]
fn adds_an_import_beside_the_same_class_with_another_name() {
    let project = project_without_imports();
    let import = "use App\\Invoices\\Domain\\InvoiceId as Id;";
    change(&project, CONTRACT, ["use A\\B;", import]);

    let (code, answer) = make_query(&project, "getInvoiceHistory");

    assert_eq!(code, 0, "{answer}");
    let without_another_name = "use App\\Invoices\\Domain\\InvoiceId;";
    assert!(
        project
            .read(CONTRACT)
            .contains(&format!("{without_another_name}\n{import}"))
    );
}
