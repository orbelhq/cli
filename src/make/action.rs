mod aggregate;
mod gesture;
mod routes;

use std::collections::{BTreeMap, BTreeSet};

use aggregate::Aggregate;
use gesture::Gesture;
use routes::NewRoute;

use super::domain_files::DomainFiles;
use super::forbidden_names::{fault_of_a_class, is_an_empty_word};
use super::taken_names;
use super::words::{self, Words};
use crate::check::php_code::short_name;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::folder::prepared_files::PreparedFiles;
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

pub(super) fn make(project: &Project, name: &str, domain: &str) -> Result<String, Failure> {
    let files = DomainFiles::read(project, domain)?;
    let gesture = Gesture::of(name, &files)?;
    refuse_the_name(name)?;
    for class in [name.to_owned(), format!("{name}Input")] {
        taken_names::refuse_an_action(project, &class)?;
    }

    let action = NewAction {
        name,
        domain: &files.name,
        gesture: &gesture,
        aggregate: Aggregate::read(&files, &gesture.aggregate)?,
        route: NewRoute::of(&gesture, &files)?,
    };
    action.aggregate.refuse_method(&gesture.method())?;

    action.write(project)?;

    Ok(action.answer())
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
    fn write(&self, project: &Project) -> Result<(), Failure> {
        let new = [
            (
                self.place("Application", ""),
                self.fill(include_str!("action/action.php.stub")),
            ),
            (
                self.place("Application", "Input"),
                self.fill(include_str!("action/input.php.stub")),
            ),
            (self.test(), self.fill(include_str!("action/test.php.stub"))),
        ];
        let places = new.each_ref().map(|(place, _)| place.clone());
        refuse_what_is_there(project, &places)?;

        let aggregate = self.changed_aggregate()?;
        let routes = self.route.write(&self.class())?;
        let changed = [aggregate.path.clone(), routes.path.clone()];
        let mut files = BTreeMap::from(new);
        files.extend([aggregate, routes].map(|file| (file.path, file.text)));

        PreparedFiles::write(&project.root, &files)?
            .move_to(&places, &changed.each_ref().map(String::as_str))
    }

    fn changed_aggregate(&self) -> Result<PhpFile, Failure> {
        let method = self.fill(include_str!("action/method.php.stub"));
        let file = self.aggregate.file;

        file.with_method(self.aggregate.name(), &method)
            .ok_or_else(|| {
                Failure::refused(format!(
                    "orbel cannot add a method to {}, so nothing was written.",
                    file.path
                ))
            })
    }

    fn class(&self) -> String {
        format!("App\\{}\\Application\\{}", self.domain, self.name)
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
            .replace("{names}", &self.route.plural())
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
             If the client sends nothing, delete {name}Input.php, and $input from {name}.php.\n",
            self.place("Application", ""),
            self.aggregate.file.path,
            self.gesture.method(),
            self.route.file_path(),
            self.route.line(name),
            self.test()
        )
    }
}

fn refuse_what_is_there(project: &Project, places: &[String]) -> Result<(), Failure> {
    let folder = Folder::new(&project.root);

    for place in places {
        if folder.may_lead_outside(place) {
            return Err(Failure::refused(format!(
                "{place} goes through a link, so nothing was written."
            )));
        }

        if project.root.join(place).exists() {
            return Err(Failure::refused(format!(
                "{place} is already there, so nothing was written."
            )));
        }
    }

    Ok(())
}
