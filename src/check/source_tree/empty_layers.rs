use std::path::{Path, PathBuf};

use crate::check::source_file::Layer;
use crate::check::source_tree::{entries, visible_files};
use crate::check::violation::{Diagnostic, Violation};
use crate::failure::Failure;

pub(super) fn check(root: &Path) -> Result<Vec<Diagnostic>, Failure> {
    let mut diagnostics = Vec::new();

    for layer in layers(root)? {
        if visible_files(&layer)?.is_empty() {
            let path = layer.strip_prefix(root).unwrap_or(&layer).to_string_lossy();
            diagnostics.push(empty_layer().at(&path, None));
        }
    }

    Ok(diagnostics)
}

fn layers(root: &Path) -> Result<Vec<PathBuf>, Failure> {
    let mut layers = Vec::new();

    for domain in folders(&root.join("src"))? {
        layers.extend(folders(&domain)?);
    }
    layers.retain(|folder| is_a_layer(folder));

    Ok(layers)
}

fn folders(parent: &Path) -> Result<Vec<PathBuf>, Failure> {
    if !parent.is_dir() {
        return Ok(Vec::new());
    }

    let mut folders = entries(parent)?;
    folders.retain(|path| path.is_dir());

    Ok(folders)
}

fn is_a_layer(folder: &Path) -> bool {
    folder
        .file_name()
        .is_some_and(|name| Layer::from_folder(&name.to_string_lossy()).is_some())
}

fn empty_layer() -> Violation {
    Violation::new("S2", "an empty layer is not created", "Remove this folder")
}
