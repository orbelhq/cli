use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use crate::check::source_file::SourceFile;
use crate::check::violation::{Diagnostic, Violation};
use crate::failure::Failure;

const KNOWN_FOLDERS: [&str; 4] = ["src", "tests", "migrations", "vendor"];

pub(crate) struct SourceTree {
    pub(crate) files: Vec<SourceFile>,
    pub(crate) diagnostics: Vec<Diagnostic>,
}

impl SourceTree {
    pub(crate) fn read(root: &Path) -> Result<Self, Failure> {
        let mut tree = Self {
            files: Vec::new(),
            diagnostics: misplaced_at_the_root(root)?,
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
    let mut diagnostics = Vec::new();

    for path in entries(root)? {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();

        if !KNOWN_FOLDERS.contains(&name.as_str()) && !php_files(path)?.is_empty() {
            let violation = Violation::new(
                "S9",
                "the code of a project is in src/, tests/ and migrations/",
                "Move it to the layer of a domain, like src/Orders/Domain/",
            );
            diagnostics.push(violation.at(&name, None));
        }
    }

    Ok(diagnostics)
}

/// The PHP files of a folder, or the file itself.
fn php_files(start: PathBuf) -> Result<Vec<PathBuf>, Failure> {
    let mut files = Vec::new();
    let mut waiting = vec![start];
    // A link can lead back to a folder that contains it.
    let mut visited = HashSet::new();

    while let Some(path) = waiting.pop() {
        if path.is_file() && is_php(&path) {
            files.push(path);
        } else if path.is_dir() && visited.insert(real_path(&path)?) {
            waiting.extend(entries(&path)?);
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
