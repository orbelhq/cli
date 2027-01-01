mod copied_packages;
mod empty_layers;
mod public_folder;

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::check::source_file::SourceFile;
use crate::check::violation::{Diagnostic, Violation};
use crate::failure::Failure;
use crate::project::copied_code::PACKAGES;

/// The folders of a PHP project, then those that Git ignores.
const KNOWN_FOLDERS: [&str; 14] = [
    "src",
    "public",
    "tests",
    "migrations",
    "docs",
    "deploy",
    "observability",
    PACKAGES,
    "data",
    "backups",
    "vendor",
    "node_modules",
    "build",
    "target",
];

pub(crate) struct SourceTree {
    pub(crate) files: Vec<SourceFile>,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

impl SourceTree {
    pub(crate) fn read(root: &Path) -> Result<Self, Failure> {
        let mut diagnostics = misplaced_at_the_root(root)?;
        diagnostics.extend(public_folder::check(root)?);
        diagnostics.extend(empty_layers::check(root)?);
        diagnostics.extend(copied_packages::check(root)?);
        let mut tree = Self {
            files: Vec::new(),
            diagnostics,
        };

        for file in php_files(&root.join("src"))? {
            let path = file.strip_prefix(root).unwrap_or(&file).to_string_lossy();

            if is_hidden(&path) {
                tree.diagnostics.push(hidden_code("src").at(&path, None));
                continue;
            }

            match SourceFile::new(&path) {
                Ok(file) => tree.files.push(file),
                Err(violation) => tree.diagnostics.push(violation.at(&path, None)),
            }
        }

        Ok(tree)
    }
}

fn misplaced_at_the_root(root: &Path) -> Result<Vec<Diagnostic>, Failure> {
    let misplaced = entries(root)?
        .into_iter()
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            let is_unknown = path.is_dir() && !KNOWN_FOLDERS.contains(&name.as_str());

            (is_unknown || is_php(&path)).then_some(name)
        })
        .map(|name| {
            Violation::new(
                "S9",
                "the root of a project holds only src/, public/, tests/, migrations/, docs/, \
                 deploy/ and observability/",
                "Move its code to the layer of a domain, like src/Orders/Domain/",
            )
            .at(&name, None)
        });

    Ok(misplaced.collect())
}

pub(crate) fn php_files(start: &Path) -> Result<Vec<PathBuf>, Failure> {
    let mut files = files_below(start)?;
    files.retain(|path| is_code(path));

    Ok(files)
}

/// The folder can be missing: a new project has no domain.
fn files_below(start: &Path) -> Result<Vec<PathBuf>, Failure> {
    let mut files = Vec::new();
    let mut pending = vec![start.to_owned()];
    // They come last, so a hidden link never takes the place of the real folder.
    let mut hidden = Vec::new();
    // A link can lead back to a folder that contains it.
    let mut visited = HashSet::new();

    while let Some(path) = pending.pop().or_else(|| hidden.pop()) {
        if !path.is_dir() {
            files.push(path);
        } else if visited.insert(real_path(&path)?) {
            let (below_hidden, below_visible): (Vec<_>, Vec<_>) = all_entries(&path)?
                .into_iter()
                .partition(|entry| is_below_a_hidden_name(start, entry));
            hidden.extend(below_hidden);
            pending.extend(below_visible);
        }
    }
    files.retain(|file| is_code(file) || !is_below_a_hidden_name(start, file));

    Ok(files)
}

/// An editor leaves links to nothing, like `.#Order.php`.
fn is_code(path: &Path) -> bool {
    path.is_file() && is_php(path)
}

/// `Path::extension` finds none in `.php`, and PHP does.
fn is_php(path: &Path) -> bool {
    path.as_os_str().as_encoded_bytes().ends_with(b".php")
}

fn is_below_a_hidden_name(start: &Path, path: &Path) -> bool {
    path.strip_prefix(start)
        .is_ok_and(|path| is_hidden(&path.to_string_lossy()))
}

fn is_hidden(path: &str) -> bool {
    path.split('/').any(|name| name.starts_with('.'))
}

fn hidden_code(folder: &str) -> Violation {
    Violation::new(
        "G10",
        format!(
            "no check reads a name that starts with a dot, so PHP code in {folder}/ cannot have one"
        ),
        format!("Remove the dot, or take the file out of {folder}/"),
    )
}

fn real_path(path: &Path) -> Result<PathBuf, Failure> {
    path.canonicalize()
        .map_err(Failure::during(format!("Cannot read {}", path.display())))
}

/// Hidden files belong to the tools of the person.
fn entries(folder: &Path) -> Result<Vec<PathBuf>, Failure> {
    let mut entries = all_entries(folder)?;
    entries.retain(|entry| !is_below_a_hidden_name(folder, entry));

    Ok(entries)
}

fn all_entries(folder: &Path) -> Result<Vec<PathBuf>, Failure> {
    fs::read_dir(folder)
        .and_then(|entries| entries.map(|entry| Ok(entry?.path())).collect())
        .map_err(Failure::during(format!("Cannot read {}", folder.display())))
}
