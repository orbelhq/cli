pub(crate) mod fingerprint;

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;
use crate::routes::program_answer;
use crate::routes::summary::{Api, Summary, unreadable_answer};
use fingerprint::Fingerprint;

pub(crate) const FILE: &str = "approved.json";
/// What the program of the project gives, and a caller or another domain counts on.
const PROMISES: [&str; 3] = ["openapi", "routes", "events"];

/// What a person accepts, as `approved.json` keeps it.
#[derive(PartialEq)]
pub(crate) struct Approval(Map<String, Value>);

impl Approval {
    pub(crate) fn last(project: &Project) -> Result<Option<Self>, Failure> {
        let folder = Folder::new(&project.root);

        if folder.may_lead_outside(FILE) {
            return Err(Failure::refused(format!(
                "{FILE} is a link, so it stays as it is."
            )));
        }

        folder
            .read(FILE)?
            .map(|text| {
                serde_json::from_str(&text)
                    .map(Self)
                    .map_err(|_| unreadable())
            })
            .transpose()
    }

    pub(crate) fn of(project: &Project, code: &Fingerprint) -> Result<Self, Failure> {
        let answer = program_answer::read(project)?;
        let summary = Summary::read(&answer)?;
        let mut content: Map<String, Value> =
            serde_json::from_str(&answer).map_err(Failure::during("Cannot read the addresses"))?;
        content.retain(|name, _| PROMISES.contains(&name.as_str()));

        if content.len() < PROMISES.len() {
            return Err(unreadable_answer());
        }

        // Its version changes each time, and promises nothing.
        if let Some(Value::Object(document)) = content.get_mut("openapi") {
            document.remove("info");
        }

        content.insert("code".to_owned(), json!(code.code));
        content.insert("migrations".to_owned(), json!(code.migrations));
        let guards = fingerprints_of_guards(&project.root, &summary.api)?;
        content.insert("guards".to_owned(), json!(guards));

        Ok(Self(content))
    }

    pub(crate) fn api(&self) -> Result<Api, Failure> {
        Api::deserialize(Value::Object(self.0.clone())).map_err(|_| unreadable())
    }

    pub(crate) fn migrations(&self) -> Result<BTreeMap<String, String>, Failure> {
        self.fingerprints("migrations")
    }

    /// The fingerprint of the file of each guard of the project.
    pub(crate) fn guards(&self) -> Result<BTreeMap<String, String>, Failure> {
        self.fingerprints("guards")
    }

    fn fingerprints(&self, name: &str) -> Result<BTreeMap<String, String>, Failure> {
        let fingerprints = self.0.get(name).cloned().unwrap_or_default();

        BTreeMap::deserialize(fingerprints).map_err(|_| unreadable())
    }

    pub(crate) fn write(self, project: &Project) -> Result<(), Failure> {
        let text = format!("{:#}\n", Value::Object(self.0));

        Folder::new(&project.root).write(FILE, &text)
    }
}

fn fingerprints_of_guards(root: &Path, api: &Api) -> Result<BTreeMap<String, String>, Failure> {
    api.routes
        .iter()
        .flat_map(|route| &route.guards)
        .filter_map(|guard| file_of(guard))
        .map(|file| fingerprint::of_file(root, Path::new(&file)).map(|code| (file, code)))
        .collect()
}

/// None for the guard of a package.
fn file_of(class: &str) -> Option<String> {
    let name = class.strip_prefix("App\\")?;

    Some(format!("src/{}.php", name.replace('\\', "/")))
}

fn unreadable() -> Failure {
    Failure::refused(format!(
        "{FILE} is not what orbel approve writes. Bring back its last version from git. If \
         that does not help, delete it, and approve everything again."
    ))
}
