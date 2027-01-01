pub(crate) mod document;

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::failure::Failure;

use document::Document;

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
    pub(crate) openapi: Document,
    pub(crate) routes: Vec<Route>,
    pub(crate) events: Vec<Event>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Route {
    /// None for an address of Orbel or of a package.
    pub(crate) domain: Option<String>,
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) webhook_actions: BTreeMap<String, String>,
    pub(super) access: Access,
    pub(crate) guards: Vec<String>,
    pub(super) accepts: Vec<String>,
    pub(super) recent_login: bool,
    pub(super) without_mfa: bool,
    pub(crate) feature: Option<String>,
    /// The sentence that an AI reads to choose this address. The first betas do not have it.
    pub(super) tool: Option<String>,
    /// The action that answers while the feature is off.
    #[serde(deserialize_with = "Option::deserialize")]
    pub(crate) otherwise: Option<String>,
    pub(super) files: Vec<ReceivedFile>,
    pub(super) max_body_bytes: u64,
    pub(super) limits: Vec<Rate>,
    pub(super) sign_in_field: Option<String>,
    pub(super) timeout_seconds: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub(crate) deprecation: Option<Deprecation>,
}

#[derive(Deserialize)]
pub(crate) struct Deprecation {
    /// A day, such as `2026-06-30`.
    pub(crate) until: String,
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
pub(crate) struct Event {
    /// The full name of its class.
    pub(crate) event: String,
    pub(crate) fields: Vec<EventField>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct EventField {
    pub(crate) name: String,
    #[serde(rename = "type")]
    pub(crate) kind: String,
    pub(crate) is_nullable: bool,
}
