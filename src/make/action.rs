mod gesture;

use std::collections::BTreeSet;

use gesture::Gesture;

use super::aggregate::Aggregate;
use super::changes::Changes;
use super::domain_files::DomainFiles;
use super::forbidden_names::{fault_of_a_class, is_an_empty_word};
use super::routes::{NewRoute, Routes};
use super::taken_names;
use super::words::{self, Words};
use crate::check::php_code::short_name;
use crate::failure::Failure;
use crate::project::Project;
use crate::project::php_file::PhpFile;

const CALLER: &str = "Orbel\\Application\\Caller";

/// Everything that the new files name.
struct NewAction<'domain> {
    name: &'domain str,
    domain: &'domain str,
    gesture: &'domain Gesture,
    aggregate: Aggregate<'domain>,
    route: NewRoute<'domain>,
}

pub(super) fn make(project: &Project, name: &str, files: &DomainFiles) -> Result<String, Failure> {
    let gesture = Gesture::of(name, files)?;
    refuse_the_name(name)?;
    for class in [name.to_owned(), format!("{name}Input")] {
        taken_names::refuse_an_action(project, &class)?;
    }

    let action = NewAction {
        name,
        domain: &files.name,
        gesture: &gesture,
        aggregate: Aggregate::read(files, &gesture.aggregate)?,
        route: new_route(name, &gesture, files)?,
    };
    action.aggregate.refuse_method(&gesture.method())?;

    action.changes()?.write(project)?;

    Ok(action.answer())
}

fn new_route<'domain>(
    name: &str,
    gesture: &Gesture,
    domain: &'domain DomainFiles,
) -> Result<NewRoute<'domain>, Failure> {
    let routes = Routes::of(domain)?;
    let parent = routes.address_of_one(short_name(&gesture.aggregate))?;

    routes.new_action(
        format!("{}/{}", parent.path, gesture.address()),
        format!("App\\{}\\Application\\{name}", domain.name),
    )
}

fn refuse_the_name(name: &str) -> Result<(), Failure> {
    let words = Words::parse(name);
    let empty = words
        .iter()
        .flat_map(Words::iter)
        .find(|word| is_an_empty_word(word))
        .map(|word| format!("The word {word} does not say what happens."));

    empty
        .or_else(|| fault_of_a_class(name))
        .map_or(Ok(()), |reason| {
            Err(Failure::WrongUsage(format!("{reason} Give another name.")))
        })
}

impl NewAction<'_> {
    fn changes(&self) -> Result<Changes, Failure> {
        let new = [
            (
                self.place("Application", ""),
                include_str!("action/action.php.stub"),
            ),
            (
                self.place("Application", "Input"),
                include_str!("action/input.php.stub"),
            ),
            (self.test(), include_str!("action/test.php.stub")),
        ];

        Ok(Changes {
            new: new.map(|(place, text)| (place, self.fill(text))).into(),
            changed: vec![self.changed_aggregate()?, self.route.write()?],
        })
    }

    fn changed_aggregate(&self) -> Result<PhpFile, Failure> {
        let method = self.fill(include_str!("action/method.php.stub"));
        let file = self.aggregate.file;

        file.with_method(self.aggregate.name(), &method)
            .ok_or_else(|| file.refused_method())
    }

    fn place(&self, layer: &str, end: &str) -> String {
        format!("src/{}/{layer}/{}{end}.php", self.domain, self.name)
    }

    fn test(&self) -> String {
        format!("tests/{}/EntryPoints/{}Test.php", self.domain, self.name)
    }

    fn fill(&self, text: &str) -> String {
        let aggregate = &self.aggregate;
        let repository = &aggregate.repository;

        text.replace("{imports}", &self.imports())
            .replace("{Domain}", self.domain)
            .replace("{Action}", self.name)
            .replace("{Name}", aggregate.short_name())
            .replace("{name}", &words::variable(aggregate.short_name()))
            .replace("{names}", &aggregate.field)
            .replace("{Repository}", short_name(&repository.name))
            .replace("{Id}", short_name(&repository.identifier))
            .replace("{OwnerId}", short_name(&repository.owner))
            .replace("{View}", short_name(&aggregate.view))
            .replace("{method}", &self.gesture.method())
            .replace("{path}", &self.route.path)
    }

    fn imports(&self) -> String {
        let repository = &self.aggregate.repository;
        let classes = BTreeSet::from([
            CALLER,
            &repository.name,
            &repository.identifier,
            &repository.owner,
            &self.aggregate.view,
        ]);
        let here = format!(
            "App\\{}\\Application\\{}",
            self.domain,
            short_name(&self.aggregate.view)
        );
        let lines: Vec<_> = classes
            .into_iter()
            .filter(|class| *class != here)
            .map(|class| format!("use {class};\n"))
            .collect();

        lines.concat()
    }

    fn answer(&self) -> String {
        let name = self.name;

        format!(
            "{} and {name}Input.php are written.\n\
             {} has a new method: {}(). It refuses to run until you write it.\n\
             {} has a new line: {}\n\
             {} has two tests for you to write.\n\
             Only its owner can run it: {} is the id of the signed in user.\n\
             If the client sends no field, delete {name}Input.php, and $input from {name}.php.\n",
            self.place("Application", ""),
            self.aggregate.file.path,
            self.gesture.method(),
            self.route.file_path(),
            self.route.line,
            self.test(),
            short_name(&self.aggregate.repository.owner)
        )
    }
}
