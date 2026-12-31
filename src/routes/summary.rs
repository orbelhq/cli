mod properties;

use std::collections::{BTreeMap, HashMap};
use std::fmt::{self, Display};

use serde::Deserialize;

use crate::failure::Failure;

pub(super) use properties::{Properties, Property};

/// What `routes --json` gives.
#[derive(Deserialize)]
pub(crate) struct Summary {
    #[serde(flatten)]
    pub(crate) api: Api,
    pub(super) listeners: Vec<Listener>,
    pub(super) schedules: Vec<Schedule>,
}

impl Summary {
    pub(crate) fn read(json: &str) -> Result<Self, Failure> {
        serde_json::from_str(json).map_err(|_| unreadable_answer())
    }
}

pub(crate) fn unreadable_answer() -> Failure {
    Failure::refused(
        "orbel cannot read the addresses that the program of the project gives. Run: \
         orbel self-update",
    )
}

/// What a caller sees, which `approved.json` keeps too.
#[derive(Deserialize)]
pub(crate) struct Api {
    pub(super) openapi: Document,
    pub(crate) routes: Vec<Route>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Route {
    /// None for an address of Orbel or of a package.
    pub(super) domain: Option<String>,
    pub(super) method: String,
    pub(super) path: String,
    pub(super) webhook_actions: BTreeMap<String, String>,
    pub(super) access: Access,
    pub(crate) guards: Vec<String>,
    pub(super) accepts: Vec<String>,
    pub(super) recent_login: bool,
    pub(super) without_mfa: bool,
    pub(super) feature: Option<String>,
    /// The action that answers while the feature is off.
    #[serde(deserialize_with = "Option::deserialize")]
    pub(super) otherwise: Option<String>,
    pub(super) files: Vec<ReceivedFile>,
    pub(super) max_body_bytes: u64,
    pub(super) limits: Vec<Rate>,
    pub(super) sign_in_field: Option<String>,
    pub(super) timeout_seconds: u64,
}

impl Route {
    pub(super) fn classes(&self) -> impl Iterator<Item = &String> {
        self.guards
            .iter()
            .chain(&self.accepts)
            .chain(&self.otherwise)
            .chain(self.webhook_actions.values())
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ReceivedFile {
    pub(super) field: String,
    pub(super) max_megabytes: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Access {
    Public,
    SignedIn,
    Signature,
}

#[derive(Deserialize)]
pub(super) struct Rate {
    pub(super) requests: u64,
    pub(super) seconds: u64,
    /// `caller`, `ip`, or the fields whose values are counted together.
    pub(super) per: Vec<String>,
}

#[derive(Deserialize)]
pub(super) struct Listener {
    pub(super) domain: Option<String>,
    pub(super) event: String,
    pub(super) action: String,
}

#[derive(Deserialize)]
pub(super) struct Schedule {
    pub(super) domain: Option<String>,
    pub(super) action: String,
    pub(super) when: Recurrence,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Recurrence {
    Every {
        every: String,
    },
    Cron {
        cron: String,
        #[serde(rename = "timeZone")]
        time_zone: String,
    },
}

#[derive(Deserialize)]
pub(super) struct Document {
    pub(super) paths: HashMap<String, HashMap<String, Operation>>,
    pub(super) components: Components,
}

#[derive(Deserialize)]
pub(super) struct Components {
    pub(super) schemas: HashMap<String, Schema>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Operation {
    #[serde(default)]
    pub(super) parameters: Vec<Parameter>,
    pub(super) request_body: Option<RequestBody>,
}

#[derive(Deserialize)]
pub(super) struct Parameter {
    pub(super) name: String,
    #[serde(rename = "in")]
    pub(super) place: Place,
    pub(super) schema: Schema,
}

#[derive(PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Place {
    Path,
    Query,
    Header,
}

#[derive(Deserialize)]
pub(super) struct RequestBody {
    pub(super) content: HashMap<String, Content>,
}

#[derive(Deserialize)]
pub(super) struct Content {
    pub(super) schema: Schema,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Schema {
    #[serde(rename = "$ref")]
    pub(super) reference: Option<String>,
    pub(super) properties: Properties,
    pub(super) min_length: Option<i64>,
    pub(super) max_length: Option<i64>,
    #[serde(rename = "enum")]
    pub(super) choices: Vec<Choice>,
    pub(super) min_items: Option<i64>,
    pub(super) max_items: Option<i64>,
    pub(super) items: Option<Box<Schema>>,
    pub(super) minimum: Option<i64>,
    pub(super) maximum: Option<i64>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum Choice {
    Text(String),
    Number(i64),
}

impl Display for Choice {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => formatter.write_str(text),
            Self::Number(number) => write!(formatter, "{number}"),
        }
    }
}
