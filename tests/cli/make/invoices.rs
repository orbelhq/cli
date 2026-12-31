use super::{make, make_domain, project};
use crate::sandbox::{Sandbox, text};

pub(super) const ENTITY: &str = "src/Invoices/Domain/Invoice.php";
pub(super) const ROUTES: &str = "src/Invoices/EntryPoints/InvoiceRoutes.php";

pub(super) const CONTRACT: &str = "src/Invoices/Application/InvoiceQueries.php";
pub(super) const SQL: &str = "src/Invoices/Infrastructure/SqlInvoiceQueries.php";

/// The file, what changes in it, and the reason that the person reads.
pub(super) type MissingPart = (&'static str, [&'static str; 2], &'static str);

pub(super) fn project_with_invoices() -> Sandbox {
    let project = project();
    let (code, answer) = make_domain(&project, &["Invoice"]);
    assert_eq!(code, 0, "{answer}");

    project
}

pub(super) fn change(project: &Sandbox, file: &str, texts: [&str; 2]) {
    let [old, new] = texts;
    let text = project.read(file);
    assert!(text.contains(old), "{file} does not have {old}");

    project.write(file, &text.replace(old, new));
}

/// A second aggregate, with what its action needs.
pub(super) fn add_aggregate(project: &Sandbox, name: &str, address: &str) {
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

pub(super) fn add_address(project: &Sandbox, address: &str) {
    let line = format!("Route::get('{address}', InvoiceQueries::class);\n");

    project.write(ROUTES, &(project.read(ROUTES) + &line));
}

/// Runs the command, which must leave the project as it was.
pub(super) fn refused(project: &Sandbox, words: &[&str]) -> (i32, String) {
    let files = [ENTITY, ROUTES, CONTRACT, SQL];
    let before = files.map(|file| project.read(file));

    let (code, answer) = make(project, &[words, &["--domain", "Invoices"]].concat());

    assert_ne!(code, 0, "{words:?} is accepted");
    assert_eq!(files.map(|file| project.read(file)), before, "{words:?}");

    (code, answer)
}

pub(super) fn assert_refused_without(parts: &[MissingPart], words: &[&str]) {
    for (file, texts, reason) in parts {
        let project = project_with_invoices();
        change(&project, file, *texts);

        let (code, answer) = refused(&project, words);

        assert_eq!(code, 1, "{answer}");
        assert!(answer.contains(reason), "{answer}");
    }
}

pub(super) fn assert_already_there(project: &Sandbox, what: &str, names: &[(&str, &str)]) {
    for (name, reason) in names {
        let (code, answer) = refused(project, &[what, name]);

        assert_eq!(code, 1, "{name}: {answer}");
        assert!(answer.contains(reason), "{name}: {answer}");
    }
}

pub(super) fn assert_check_accepts(project: &Sandbox) {
    let output = project.orbel(&["check"]).output().unwrap();

    let refusals = text(&output.stderr);
    assert!(!refusals.contains("src/Invoices"), "{refusals}");
}
