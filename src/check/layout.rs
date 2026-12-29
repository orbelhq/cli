use std::fs;
use std::path::{Path, PathBuf};

use crate::check::place::Place;
use crate::check::refusal::Refusal;
use crate::failure::Failure;

pub(crate) struct Layout {
    pub(crate) places: Vec<Place>,
    pub(crate) refusals: Vec<Refusal>,
}

impl Layout {
    pub(crate) fn read(root: &Path) -> Result<Self, Failure> {
        let mut layout = Self {
            places: Vec::new(),
            refusals: Vec::new(),
        };

        for path in php_files(root.join("src"))? {
            let file = path.strip_prefix(root).unwrap_or(&path).to_string_lossy();

            match Place::new(&file) {
                Ok(place) => layout.places.push(place),
                Err(fault) => layout.refusals.push(fault.at(&file, None)),
            }
        }

        Ok(layout)
    }
}

fn php_files(source: PathBuf) -> Result<Vec<PathBuf>, Failure> {
    let mut files = Vec::new();
    // A new project has no src/ yet.
    let mut folders: Vec<PathBuf> = source.is_dir().then_some(source).into_iter().collect();

    while let Some(folder) = folders.pop() {
        let (inside, others): (Vec<PathBuf>, Vec<PathBuf>) = entries(&folder)?
            .into_iter()
            .partition(|path| path.is_dir());

        folders.extend(inside);
        files.extend(others.into_iter().filter(|path| is_php(path)));
    }

    Ok(files)
}

fn is_php(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension == "php")
}

fn entries(folder: &Path) -> Result<Vec<PathBuf>, Failure> {
    fs::read_dir(folder)
        .and_then(|entries| {
            entries
                .map(|entry| entry.map(|entry| entry.path()))
                .collect()
        })
        .map_err(Failure::during(format!("Cannot read {}", folder.display())))
}
