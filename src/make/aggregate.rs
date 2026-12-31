use super::domain_files::DomainFiles;
use super::words;
use crate::check::parser;
use crate::check::php_code::{Role, short_name};
use crate::check::source_file::Layer;
use crate::failure::Failure;
use crate::project::php_file::{DeclaredClass, PhpFile};

const VIEW: &str = "Orbel\\Application\\View";
const AGGREGATE_ROOT: &str = "Orbel\\Domain\\AggregateRoot";

/// The core gives these methods to every aggregate.
const METHODS_OF_THE_CORE: [&str; 3] = ["version", "record", "recordedEvents"];

/// The complete name of each aggregate of the domain.
pub(super) fn names(domain: &DomainFiles) -> Vec<String> {
    domain
        .classes(Layer::Domain)
        .filter(|class| !class.is_abstract && class.parent.as_deref() == Some(AGGREGATE_ROOT))
        .map(|class| class.name.clone())
        .collect()
}

pub(super) fn none_in(domain: &str) -> Failure {
    Failure::refused(format!(
        "No class of src/{domain}/Domain extends AggregateRoot, so nothing was written."
    ))
}

/// The complete name of its identifier, such as `InvoiceId`.
pub(super) fn identifier<'domain>(
    domain: &'domain DomainFiles,
    aggregate: &str,
) -> Result<&'domain str, Failure> {
    let name = format!("{aggregate}Id");
    let class = domain.class(Layer::Domain, &name)?;

    class
        .map(|class| class.name.as_str())
        .ok_or_else(|| missing(&format!("The event needs {name} in src/{}.", domain.name)))
}

/// What an action uses to change an aggregate.
pub(super) struct Aggregate<'domain> {
    pub(super) file: &'domain PhpFile,
    class: &'domain DeclaredClass,
    methods: Vec<String>,
    /// The field that holds the repository in the other actions.
    pub(super) field: String,
    pub(super) repository: Repository,
    pub(super) view: String,
}

/// The complete name of the interface, and of what its method `get` receives.
pub(super) struct Repository {
    pub(super) name: String,
    pub(super) identifier: String,
    /// Whose it is, such as `OwnerId`.
    pub(super) owner: String,
}

impl<'domain> Aggregate<'domain> {
    pub(super) fn read(domain: &'domain DomainFiles, name: &str) -> Result<Self, Failure> {
        let (file, class) = domain
            .file_of(name)
            .and_then(|file| Some((file, file.class(name)?)))
            .ok_or_else(|| missing(&format!("There is no class {name}.")))?;
        file.refuse_an_error()?;

        let repository = Repository::of(domain, class.short_name())?;

        Ok(Self {
            file,
            class,
            methods: domain.methods_of(class)?,
            field: field_of(&repository.name, domain)
                .unwrap_or_else(|| words::plural_variable(class.short_name())),
            repository,
            view: view(domain, class.short_name(), "action")?,
        })
    }

    pub(super) fn name(&self) -> &str {
        &self.class.name
    }

    pub(super) fn short_name(&self) -> &str {
        self.class.short_name()
    }

    pub(super) fn refuse_method(&self, name: &str) -> Result<(), Failure> {
        let is_taken = METHODS_OF_THE_CORE
            .iter()
            .copied()
            .chain(self.methods.iter().map(String::as_str))
            .any(|method| method.eq_ignore_ascii_case(name));

        if is_taken {
            return Err(Failure::refused(format!(
                "{} already has the method {name}(), so nothing was written. Give another name.",
                self.short_name()
            )));
        }

        Ok(())
    }
}

impl Repository {
    fn of(domain: &DomainFiles, aggregate: &str) -> Result<Self, Failure> {
        let interface = domain.class(Layer::Domain, &format!("{aggregate}Repository"))?;
        let received = interface
            .filter(|interface| {
                let save = interface.method("save");

                save.is_some_and(|save| save.parameters.len() == 1)
            })
            .and_then(|interface| Some((interface, interface.method("get")?)));
        let identifier = format!("{aggregate}Id");
        let is_the_identifier = |class: &str| short_name(class) == identifier;

        match received.map(|(interface, get)| (interface, get.parameters.as_slice())) {
            Some((interface, [Some(one), Some(owner)]))
                if is_the_identifier(one) && short_name(owner).ends_with("Id") =>
            {
                Ok(Self {
                    name: interface.name.clone(),
                    identifier: one.clone(),
                    owner: owner.clone(),
                })
            }
            Some((_, [Some(one)])) if is_the_identifier(one) => Err(without_an_owner(aggregate)),
            _ => Err(missing(&format!(
                "The action needs {aggregate}Repository, with get({identifier} $id, OwnerId \
                 $ownerId) and save({aggregate} ${}).",
                words::variable(aggregate)
            ))),
        }
    }
}

/// The domain of the users is like this: a user has no owner.
fn without_an_owner(aggregate: &str) -> Failure {
    missing(&format!(
        "{aggregate}Repository finds {aggregate} without its owner, so any signed in user could \
         run this action. Write it yourself, with a guard on its address."
    ))
}

fn field_of(repository: &str, domain: &DomainFiles) -> Option<String> {
    domain.in_layer(Layer::Application).find_map(|file| {
        let classes = parser::parse(&file.text).classes;
        let types = classes.into_iter().flat_map(|class| class.definition.types);

        types
            .filter(|named| named.name == repository)
            .find_map(|named| match named.role {
                Role::Field(name) => Some(name),
                Role::Saved | Role::Returned => None,
            })
    })
}

/// `subject` is what needs it, for the person who reads the refusal.
pub(super) fn view(
    domain: &DomainFiles,
    aggregate: &str,
    subject: &str,
) -> Result<String, Failure> {
    let view = domain
        .class(Layer::Application, &format!("{aggregate}View"))?
        .filter(|class| class.parent.as_deref() == Some(VIEW));

    view.map(|class| class.name.clone()).ok_or_else(|| {
        missing(&format!(
            "The {subject} needs {aggregate}View, a class of src/{}/Application that extends View.",
            domain.name
        ))
    })
}

pub(super) fn missing(what: &str) -> Failure {
    Failure::refused(format!("{what} Nothing was written."))
}
