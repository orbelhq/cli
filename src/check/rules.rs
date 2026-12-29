use std::collections::HashSet;

use crate::check::code::{Class, Classes, Code, What};
use crate::check::names::{self, Owner};
use crate::check::place::{Layer, Place};
use crate::check::refusal::{Fault, Refusal};
use crate::check::{text, time};

const DATABASE: &str = "Orbel\\Persistence\\Database";

pub(crate) fn judge(place: &Place, code: &Code, classes: &Classes<'_>) -> Vec<Refusal> {
    if !code.errors.is_empty() {
        return unreadable(place, code);
    }

    let judge = Judge { place, classes };
    let mut said = HashSet::new();
    let misplaced = code
        .classes
        .iter()
        .filter_map(|class| Some((class.line, judge.misplaced(class)?)));
    let mentions = code
        .mentions
        .iter()
        .filter_map(|mention| Some((mention.line, judge.mention(&mention.what)?)));

    misplaced
        .chain(mentions)
        .filter(|(_, fault)| said.insert(fault.clone()))
        .map(|(line, fault)| fault.at(&place.file, Some(line)))
        .collect()
}

fn unreadable(place: &Place, code: &Code) -> Vec<Refusal> {
    code.errors
        .iter()
        .map(|error| {
            let fault = Fault {
                what: format!("PHP cannot read this file: {}", error.text),
                how: "Correct it first".to_owned(),
                rule: None,
            };

            fault.at(&place.file, Some(error.line))
        })
        .collect()
}

struct Judge<'check> {
    place: &'check Place,
    classes: &'check Classes<'check>,
}

impl Judge<'_> {
    fn misplaced(&self, class: &Class) -> Option<Fault> {
        let expected = self.place.class();

        (class.name != expected).then(|| {
            Fault::new(
                "N1",
                format!("this file holds {}", class.name),
                format!("By its place, it holds only {expected}: move or rename one of them"),
            )
        })
    }

    fn mention(&self, what: &What) -> Option<Fault> {
        match what {
            What::Import(name) => self.name(name),
            What::Class(name) => self.name(name).or_else(|| self.read_through(name)),
            What::StaticCall { class, method } => {
                self.name(class).or_else(|| self.identifier(class, method))
            }
            What::Function(name) => self.function(name),
            What::CurrentTime(class) => self
                .is_business()
                .then(|| self.time(&format!("new {class}"))),
            What::Text(text) => self.sql(text),
        }
    }

    fn name(&self, name: &str) -> Option<Fault> {
        match Owner::of(name) {
            Owner::Php
            | Owner::Project {
                domain: "Shared", ..
            } => None,
            Owner::Project { domain, .. } if domain != self.place.domain => Some(self.other(name)),
            Owner::Project { layer, .. } => self.own(name, layer),
            Owner::Kernel => (!names::gives(name, self.place.layer)).then(|| self.forbidden(name)),
            Owner::Chance => self.is_business().then(|| self.time(name)),
            Owner::Outside => self.outside(name),
        }
    }

    fn own(&self, name: &str, layer: Option<Layer>) -> Option<Fault> {
        let is_known = match (self.place.layer, layer?) {
            (Layer::Domain, used) => used == Layer::Domain,
            (Layer::Application, used) => matches!(used, Layer::Domain | Layer::Application),
            (Layer::Infrastructure, used) => used != Layer::Api,
            (Layer::Api, used) => used != Layer::Infrastructure || self.place.is_channels(),
        };

        if !is_known {
            return Some(self.forbidden(name));
        }

        let calls_an_action = self.place.layer == Layer::Application
            && name != self.place.class()
            && self.classes.is_action(name);

        calls_an_action.then(|| {
            Fault::new(
                "C10",
                format!("an action does not use another one, {name}"),
                "Put what they share in the entity, or let the second one listen to an event",
            )
        })
    }

    fn read_through(&self, name: &str) -> Option<Fault> {
        if !self.place.is_queries() {
            return None;
        }

        (name == DATABASE || self.classes.is_aggregate(name)).then(|| {
            Fault::new(
                "D2",
                format!("a read does not go through {name}"),
                "Read the table with Orbel\\Persistence\\Reads, and answer a view",
            )
        })
    }

    fn identifier(&self, class: &str, method: &str) -> Option<Fault> {
        let is_new = self.place.layer == Layer::Domain
            && method.eq_ignore_ascii_case("new")
            && self.classes.is_identifier(class);

        is_new.then(|| {
            Fault::new(
                "C7",
                format!("the domain does not create an identifier with {class}::new()"),
                "The action creates it, and gives it to the entity",
            )
        })
    }

    fn function(&self, name: &str) -> Option<Fault> {
        if time::is_clock_or_chance(name) {
            return self.is_business().then(|| self.time(&format!("{name}()")));
        }

        self.name(name)
    }

    fn sql(&self, text: &str) -> Option<Fault> {
        (self.place.layer != Layer::Infrastructure && text::is_sql(text))
            .then(|| self.forbidden("SQL"))
    }

    fn outside(&self, name: &str) -> Option<Fault> {
        (self.place.layer != Layer::Infrastructure).then(|| self.forbidden(name))
    }

    fn is_business(&self) -> bool {
        matches!(self.place.layer, Layer::Domain | Layer::Application)
    }

    fn time(&self, name: &str) -> Fault {
        Fault::new(
            "C7",
            format!(
                "{} does not read the time or chance with {name}",
                self.place.layer
            ),
            "The time is in $caller->now, and the action gives it to the entity",
        )
    }

    fn other(&self, name: &str) -> Fault {
        Fault::new(
            "S4",
            format!("a domain does not use the inside of another one, {name}"),
            format!(
                "Ask through a Gateway of {}, read its table to show it, or listen to its event",
                self.place.domain
            ),
        )
    }

    fn forbidden(&self, name: &str) -> Fault {
        Fault::new(
            "S3",
            format!("{} cannot use {name}", self.place.layer),
            match self.place.layer {
                Layer::Domain => {
                    "It knows only PHP and the domain words of the kernel: receive the value as a parameter"
                }
                Layer::Application => {
                    "Ask through an interface of Application/, and write its class in Infrastructure/"
                }
                Layer::Infrastructure => "Move what both need to Application/",
                Layer::Api => "Call an action or a read of Application/",
            },
        )
    }
}
