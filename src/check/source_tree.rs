use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::check::source_file::SourceFile;
use crate::check::violation::{Diagnostic, Violation};
use crate::failure::Failure;

/// The folders of a PHP project, then those that Git ignores.
const KNOWN_FOLDERS: [&str; 11] = [
    "src",
    "public",
    "tests",
    "migrations",
    "docs",
    "deploy",
    "data",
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
        diagnostics.extend(misplaced_in_public(root)?);
        let mut tree = Self {
            files: Vec::new(),
            diagnostics,
        };

        for file in php_files(root.join("src"))? {
            let path = file.strip_prefix(root).unwrap_or(&file).to_string_lossy();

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
                "the root of a project holds only src/, public/, tests/, migrations/, docs/ \
                 and deploy/",
                "Move its code to the layer of a domain, like src/Orders/Domain/",
            )
            .at(&name, None)
        });

    Ok(misplaced.collect())
}

/// The server of the project shows this folder to everybody.
fn misplaced_in_public(root: &Path) -> Result<Vec<Diagnostic>, Failure> {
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

    Ok(misplaced.collect())
}

/// The folder can be missing: a new project has no domain.
fn php_files(start: PathBuf) -> Result<Vec<PathBuf>, Failure> {
    let mut files = Vec::new();
    let mut pending = vec![start];
    // A link can lead back to a folder that contains it.
    let mut visited = HashSet::new();

    while let Some(path) = pending.pop() {
        if path.is_file() && is_php(&path) {
            files.push(path);
        } else if path.is_dir() && visited.insert(real_path(&path)?) {
            pending.extend(entries(&path)?);
        }
    }

    Ok(files)
}

fn is_php(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "php")
}

fn real_path(path: &Path) -> Result<PathBuf, Failure> {
    path.canonicalize()
        .map_err(Failure::during(format!("Cannot read {}", path.display())))
}

/// Hidden files belong to the tools of the person.
fn entries(folder: &Path) -> Result<Vec<PathBuf>, Failure> {
    fs::read_dir(folder)
        .and_then(Iterator::collect::<Result<Vec<fs::DirEntry>, _>>)
        .map(|entries| {
            entries
                .into_iter()
                .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
                .map(|entry| entry.path())
                .collect()
        })
        .map_err(Failure::during(format!("Cannot read {}", folder.display())))
}
