use std::collections::HashMap;

const IDENTIFIER: &str = "Orbel\\Domain\\Identifier";
const AGGREGATE: &str = "Orbel\\Domain\\AggregateRoot";

/// What the rules need to know of a PHP file.
#[derive(Debug, Default)]
pub(crate) struct Code {
    pub(crate) classes: Vec<Class>,
    pub(crate) mentions: Vec<Mention>,
    pub(crate) errors: Vec<SyntaxError>,
}

#[derive(Debug)]
pub(crate) struct Class {
    pub(crate) line: u32,
    pub(crate) name: String,
    pub(crate) parent: Option<String>,
    pub(crate) has_run: bool,
}

#[derive(Debug)]
pub(crate) struct SyntaxError {
    pub(crate) line: u32,
    pub(crate) text: String,
}

#[derive(Debug)]
pub(crate) struct Mention {
    pub(crate) line: u32,
    pub(crate) what: What,
}

/// Every name is complete, whatever the file imports.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum What {
    Import(String),
    Class(String),
    StaticCall { class: String, method: String },
    Function(String),
    CurrentTime(String),
    Text(String),
}

pub(crate) struct Classes<'code> {
    by_name: HashMap<&'code str, &'code Class>,
}

impl<'code> Classes<'code> {
    pub(crate) fn of(files: impl Iterator<Item = &'code Code>) -> Self {
        let by_name = files
            .flat_map(|code| &code.classes)
            .map(|class| (class.name.as_str(), class))
            .collect();

        Self { by_name }
    }

    pub(crate) fn is_action(&self, name: &str) -> bool {
        name.contains("\\Application\\")
            && self.by_name.get(name).is_some_and(|class| class.has_run)
    }

    pub(crate) fn is_identifier(&self, name: &str) -> bool {
        self.extends(name, IDENTIFIER)
    }

    pub(crate) fn is_aggregate(&self, name: &str) -> bool {
        self.extends(name, AGGREGATE)
    }

    fn extends(&self, name: &str, parent: &str) -> bool {
        self.by_name
            .get(name)
            .is_some_and(|class| class.parent.as_deref() == Some(parent))
    }
}
