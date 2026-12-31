mod properties;

use std::collections::{BTreeMap, HashMap};
use std::fmt::{self, Display};

use serde::Deserialize;

pub(crate) use properties::{Properties, Property};

const SCHEMAS: &str = "#/components/schemas/";

#[derive(Deserialize)]
pub(crate) struct Document {
    pub(crate) paths: HashMap<String, HashMap<String, Operation>>,
    pub(crate) components: Components,
}

impl Document {
    /// The schema itself, or the one that its reference names.
    pub(crate) fn resolve<'schema>(&'schema self, schema: &'schema Schema) -> &'schema Schema {
        schema
            .reference
            .as_deref()
            .and_then(|reference| reference.strip_prefix(SCHEMAS))
            .and_then(|name| self.components.schemas.get(name))
            .unwrap_or(schema)
    }
}

#[derive(Deserialize)]
pub(crate) struct Components {
    pub(crate) schemas: HashMap<String, Schema>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Operation {
    #[serde(default)]
    pub(crate) parameters: Vec<Parameter>,
    pub(crate) request_body: Option<RequestBody>,
    pub(crate) responses: BTreeMap<String, Answer>,
}

#[derive(Deserialize)]
pub(crate) struct Answer {
    /// Empty for an answer without a body.
    #[serde(default)]
    pub(crate) content: BTreeMap<String, Content>,
}

#[derive(Deserialize)]
pub(crate) struct Parameter {
    pub(crate) name: String,
    #[serde(rename = "in")]
    pub(crate) place: Place,
    #[serde(default)]
    pub(crate) required: bool,
    pub(crate) schema: Schema,
}

#[derive(PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Place {
    Path,
    Query,
    Header,
}

#[derive(Deserialize)]
pub(crate) struct RequestBody {
    #[serde(default)]
    pub(crate) required: bool,
    pub(crate) content: BTreeMap<String, Content>,
}

#[derive(Deserialize)]
pub(crate) struct Content {
    pub(crate) schema: Schema,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Schema {
    #[serde(rename = "$ref")]
    pub(crate) reference: Option<String>,
    #[serde(rename = "type")]
    pub(crate) kind: Option<Kind>,
    pub(crate) format: Option<String>,
    pub(crate) any_of: Vec<Schema>,
    pub(crate) properties: Properties,
    pub(crate) required: Vec<String>,
    pub(crate) min_length: Option<i64>,
    pub(crate) max_length: Option<i64>,
    #[serde(rename = "enum")]
    pub(crate) choices: Vec<Choice>,
    pub(crate) min_items: Option<i64>,
    pub(crate) max_items: Option<i64>,
    pub(crate) items: Option<Box<Schema>>,
    pub(crate) minimum: Option<i64>,
    pub(crate) maximum: Option<i64>,
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Kind {
    One(String),
    Several(Vec<String>),
}

#[derive(Deserialize)]
#[serde(untagged)]
pub(crate) enum Choice {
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
