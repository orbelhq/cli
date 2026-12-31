use super::forbidden_names::{is_a_class_of_the_files, is_a_word_of_mysql, is_a_word_of_php};
use super::words::Words;
use crate::failure::Failure;

const LONGEST_NAME: usize = 40;
const SHARED: &str = "Shared";

/// What the domain holds, for one and for several.
pub(super) struct Names {
    one: Words,
    several: Words,
}

impl Names {
    pub(super) fn of_one(name: &str) -> Result<Self, Failure> {
        let one = parse(name)?;

        if one.look_plural() {
            return Err(Failure::WrongUsage(format!(
                "\"{name}\" looks like several. Give the name of one, like: orbel make domain \
                 Invoice\nIf it is the name of one, give its plural too: orbel make domain {name} \
                 --plural {name}"
            )));
        }

        let several = one.plural();

        Self { one, several }.accepted()
    }

    pub(super) fn with_plural(name: &str, plural: &str) -> Result<Self, Failure> {
        Self {
            one: parse(name)?,
            several: parse(plural)?,
        }
        .accepted()
    }

    fn accepted(self) -> Result<Self, Failure> {
        let name = self.one.pascal_case();
        let table = self.table();
        let refusal = if is_a_word_of_php(&name) {
            format!("PHP keeps the word {name} for itself, so no class can have this name.")
        } else if is_a_class_of_the_files(&name) {
            format!("The files of a domain already use another class named {name}.")
        } else if is_a_word_of_mysql(&table) {
            format!("MySQL keeps the word {table} for itself, so no table can have this name.")
        } else if self.domain() == SHARED {
            "src/Shared/ holds only Domain/, for a value that several domains share.".to_owned()
        } else {
            return Ok(self);
        };

        Err(Failure::WrongUsage(format!("{refusal} Give another name.")))
    }

    pub(super) fn aggregate(&self) -> String {
        self.one.pascal_case()
    }

    pub(super) fn domain(&self) -> String {
        self.several.pascal_case()
    }

    pub(super) fn table(&self) -> String {
        self.several.snake_case()
    }

    pub(super) fn fill(&self, text: &str) -> String {
        text.replace("{Names}", &self.domain())
            .replace("{Name}", &self.aggregate())
            .replace("{names}", &self.several.camel_case())
            .replace("{name}", &self.one.camel_case())
            .replace("{table}", &self.table())
            .replace("{address}", &self.several.kebab_case())
    }
}

fn parse(name: &str) -> Result<Words, Failure> {
    let words = Words::parse(name).filter(|_| name.len() <= LONGEST_NAME);

    words.ok_or_else(|| {
        Failure::WrongUsage(format!(
            "\"{name}\" cannot be a name here. Write it like Invoice or OrderItem: letters and \
             digits, first a capital letter, {LONGEST_NAME} characters at most."
        ))
    })
}
