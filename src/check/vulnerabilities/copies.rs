use std::collections::BTreeMap;

use serde_json::json;

use super::{Advisory, Found, audit};
use crate::check::violation::{Diagnostic, Violation};
use crate::composer;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;
use crate::project::copied_code::{Copy, FILE, Origin};

/// Composer does not know which version a copy comes from, so each version has its own audit.
pub(super) fn search(project: &Project, copies: &[Copy]) -> Result<Found, Failure> {
    let mut found = Found::default();

    for (origin, copies) in by_origin(copies) {
        let folder = lock_file_of(project, origin)?;
        let Some(list) = audit(&project.root.join(&folder))? else {
            found.command_without_a_list = Some(composer::command_line(&format!(
                "audit --locked --working-dir={folder}"
            )));
            continue;
        };
        found.ignored += list.ignored;
        found.refused.extend(copies.iter().flat_map(|copy| {
            list.advisories
                .iter()
                .filter(|advisory| !copy.corrected.contains(&advisory.id))
                .map(|advisory| vulnerable_copy(project, copy, advisory))
        }));
    }

    Ok(found)
}

fn by_origin(copies: &[Copy]) -> BTreeMap<&Origin, Vec<&Copy>> {
    let mut origins: BTreeMap<_, Vec<_>> = BTreeMap::new();

    for copy in copies {
        origins.entry(&copy.origin).or_default().push(copy);
    }

    origins
}

/// A lock file with this version alone, which Composer can then judge as any other. It stays, so
/// that two checks at once read the same one.
fn lock_file_of(project: &Project, origin: &Origin) -> Result<String, Failure> {
    let Origin { package, version } = origin;
    let name = format!(".orbel/audit/{package}/{version}");
    let folder = Folder::new(&project.root);
    let lock_file = json!({
        "packages": [{"name": package, "version": version}],
        "packages-dev": [],
    });
    folder.refuse_a_link(&name)?;
    folder.write(&format!("{name}/composer.json"), "{}")?;
    folder.write(&format!("{name}/composer.lock"), &lock_file.to_string())?;

    Ok(name)
}

fn vulnerable_copy(project: &Project, copy: &Copy, advisory: &Advisory) -> Diagnostic {
    let Copy { folder, origin, .. } = copy;
    let hint = if project.root.join(folder).is_dir() {
        format!(
            "Correct it in {folder}, then note it in the line of {folder}: \
             \"corrected\": [\"{}\"]",
            advisory.id
        )
    } else {
        format!("{folder} does not exist: write its new name there, or remove its line")
    };

    Violation::new(
        "Q9",
        format!(
            "{folder} comes from {} {}, which has a known vulnerability: {advisory}",
            origin.package, origin.version
        ),
        hint,
    )
    .at(FILE, None)
}
