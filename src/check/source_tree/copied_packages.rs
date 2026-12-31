use std::path::Path;

use crate::check::source_tree::{entries, hidden_code, is_hidden, php_files};
use crate::check::violation::{Diagnostic, Violation};
use crate::failure::Failure;
use crate::project::copied_code::{CopiedCode, PACKAGES, is_left_alone};

/// The layers do not exist in a copied package, so the code of the project stays out of here.
pub(super) fn check(root: &Path) -> Result<Vec<Diagnostic>, Failure> {
    let packages = root.join(PACKAGES);

    if !packages.is_dir() {
        return Ok(Vec::new());
    }

    let copies = CopiedCode::read(root)?;
    let code_of_the_project = entries(&packages)?
        .into_iter()
        .map(|package| relative(root, &package))
        .filter(|package| !copies.names(package))
        .map(|package| code_of_the_project().at(&package, None));
    let hidden = php_files(&packages)?
        .into_iter()
        .map(|file| relative(root, &file))
        .filter(|path| is_hidden(path) && !is_left_alone_in_a_copy(path, &copies))
        .map(|path| hidden_code(PACKAGES).at(&path, None));

    Ok(code_of_the_project.chain(hidden).collect())
}

fn is_left_alone_in_a_copy(path: &str, copies: &CopiedCode) -> bool {
    match path.split('/').collect::<Vec<_>>()[..] {
        [PACKAGES, package, folder, _, ..] => {
            is_left_alone(folder) && copies.names(&format!("{PACKAGES}/{package}"))
        }
        _ => false,
    }
}

fn relative(root: &Path, path: &Path) -> String {
    let path = path.strip_prefix(root).unwrap_or(path);

    path.to_string_lossy().into_owned()
}

fn code_of_the_project() -> Violation {
    Violation::new(
        "S9",
        "packages/ holds only the code that orbel add copied",
        "Move this code to the layer of a domain, like src/Orders/Domain/",
    )
}
