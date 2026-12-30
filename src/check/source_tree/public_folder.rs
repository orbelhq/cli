use std::fs;
use std::path::Path;

use crate::check::source_tree::entries;
use crate::check::violation::{Diagnostic, Violation};
use crate::failure::Failure;

const INDEX: &str = include_str!("index.php");

/// The server of the project shows this folder to everybody.
pub(super) fn check(root: &Path) -> Result<Vec<Diagnostic>, Failure> {
    let public = root.join("public");

    if !public.is_dir() {
        return Ok(Vec::new());
    }

    let misplaced = entries(&public)?
        .into_iter()
        .filter_map(|path| Some(path.file_name()?.to_string_lossy().into_owned()))
        .filter(|name| name != "index.php")
        .map(|name| {
            Violation::new(
                "S9",
                "public/ holds only index.php",
                "Move its code to src/, or remove it",
            )
            .at(&format!("public/{name}"), None)
        });

    Ok(misplaced.chain(check_index(&public)?).collect())
}

fn check_index(public: &Path) -> Result<Option<Diagnostic>, Failure> {
    let index = public.join("index.php");

    if !index.is_file() {
        return Ok(None);
    }

    let content = fs::read(index).map_err(Failure::during("Cannot read public/index.php"))?;
    let is_unchanged = String::from_utf8_lossy(&content).lines().eq(INDEX.lines());

    Ok((!is_unchanged).then(|| {
        Violation::new(
            "S9",
            "this file stays as orbel new wrote it",
            "Move what you added to src/, and put back the text below",
        )
        .followed_by(INDEX)
        .at("public/index.php", None)
    }))
}
