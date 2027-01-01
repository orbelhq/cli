use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::failure::Failure;

/// Composer unpacks the packages with it.
const FOR_COMPOSER: &str = "zip";

#[derive(Deserialize)]
struct Package {
    #[serde(default)]
    require: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct LockFile {
    packages: Vec<Package>,
}

/// The extensions of PHP that the project and its packages ask for.
pub(super) fn extensions_of(root: &Path) -> Result<String, Failure> {
    let project: Package = read(root, "composer.json")?;
    let lock: LockFile = read(root, "composer.lock")?;
    let mut names: BTreeSet<_> = lock
        .packages
        .iter()
        .chain([&project])
        .flat_map(|package| package.require.keys())
        .filter_map(|name| name.strip_prefix("ext-"))
        .collect();
    names.insert(FOR_COMPOSER);

    Ok(names.into_iter().collect::<Vec<_>>().join(" "))
}

fn read<Content: DeserializeOwned>(root: &Path, name: &str) -> Result<Content, Failure> {
    let text = fs::read(root.join(name)).map_err(Failure::during(format!("Cannot read {name}")))?;

    serde_json::from_slice(&text).map_err(Failure::during(format!("Cannot read {name}")))
}
