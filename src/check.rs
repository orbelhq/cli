mod code;
mod layout;
mod names;
mod place;
mod reader;
mod refusal;
mod rules;
mod text;
mod time;

use std::fs;
use std::path::Path;

use code::{Classes, Code};
use layout::Layout;
use place::Place;
use refusal::Refusal;

use crate::failure::Failure;
use crate::project::Project;

pub(crate) fn check(project: &Project) -> Result<String, Failure> {
    let layout = Layout::read(&project.root)?;
    let mut refusals = layout.refusals;
    let files = layout
        .places
        .into_iter()
        .map(|place| read(&project.root, &place).map(|code| (place, code)))
        .collect::<Result<Vec<(Place, Code)>, Failure>>()?;
    let classes = Classes::of(files.iter().map(|(_, code)| code));

    for (place, code) in &files {
        refusals.extend(rules::judge(place, code, &classes));
    }

    if refusals.is_empty() {
        return Ok("layers: OK\n".to_owned());
    }

    Err(Failure::refused(list(refusals)))
}

fn read(root: &Path, place: &Place) -> Result<Code, Failure> {
    let source = fs::read_to_string(root.join(&place.file))
        .map_err(Failure::during(format!("Cannot read {}", place.file)))?;

    Ok(reader::read(&source))
}

fn list(mut refusals: Vec<Refusal>) -> String {
    refusals.sort();
    let lines: Vec<String> = refusals.iter().map(ToString::to_string).collect();

    lines.join("\n")
}
