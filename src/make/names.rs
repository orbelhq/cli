use super::forbidden_names::{
    is_a_class_of_the_files, is_a_word_of_php, is_a_word_of_sql, is_an_empty_word,
};
use super::words::Words;
use crate::failure::Failure;
use crate::project::shared_folder;

/// `PostgreSQL` cuts a name after 63 letters, and the name of the index adds `_owner`.
const LONGEST_NAME: usize = 50;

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
                 Invoice\nIf one is really called {name}, run: orbel make domain {name} --plural \
                 {name}"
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
        let reason = self
            .fault_of_the_class()
            .or_else(|| self.fault_of_the_table())
            .or_else(|| self.fault_of_the_folder());

        reason.map_or(Ok(self), |reason| {
            Err(Failure::WrongUsage(format!("{reason} Give another name.")))
        })
    }

    fn fault_of_the_class(&self) -> Option<String> {
        let name = self.aggregate();

        if let Some(word) = self.words().find(|word| is_an_empty_word(word)) {
            return Some(format!("The word {word} does not say what the thing is."));
        }

        if is_a_word_of_php(&name) {
            return Some(format!(
                "PHP keeps the word {name} for itself, so no class can have this name."
            ));
        }

        is_a_class_of_the_files(&name)
            .then(|| format!("The files of a domain already use another class named {name}."))
    }

    fn fault_of_the_table(&self) -> Option<String> {
        let table = self.table();

        if table.len() > LONGEST_NAME {
            return Some(format!(
                "The table would be named {table}, and {LONGEST_NAME} characters are the most."
            ));
        }

        is_a_word_of_sql(&table).then(|| {
            format!("A database keeps the word {table} for itself, so no table can have this name.")
        })
    }

    fn fault_of_the_folder(&self) -> Option<String> {
        (self.domain() == shared_folder::NAME).then(|| shared_folder::WHAT_IT_HOLDS.to_owned())
    }

    fn words(&self) -> impl Iterator<Item = &String> {
        self.one.iter().chain(self.several.iter())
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
