use crate::check::php_code::short_name;
use crate::check::source_file::Layer;
use crate::failure::Failure;
use crate::make::domain_files::DomainFiles;
use crate::make::words;
use crate::project::php_file::{DeclaredClass, PhpFile};

const AGGREGATE_ROOT: &str = "Orbel\\Domain\\AggregateRoot";

/// The core gives these methods to every aggregate.
const METHODS_OF_THE_CORE: [&str; 3] = ["version", "record", "recordedEvents"];

/// The complete name of each aggregate of the domain.
pub(super) fn names(domain: &DomainFiles) -> Vec<String> {
    domain
        .classes(Layer::Domain)
        .filter(|class| class.parent.as_deref() == Some(AGGREGATE_ROOT))
        .map(|class| class.name.clone())
        .collect()
}

/// What an action uses to change an aggregate.
pub(super) struct Aggregate<'domain> {
    pub(super) file: &'domain PhpFile,
    class: &'domain DeclaredClass,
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

        Ok(Self {
            file,
            class,
            repository: Repository::of(domain, class.short_name())?,
            view: view(domain, class.short_name())?,
        })
    }

    pub(super) fn name(&self) -> &str {
        &self.class.name
    }

    pub(super) fn short_name(&self) -> &str {
        self.class.short_name()
    }

    pub(super) fn refuse_method(&self, name: &str) -> Result<(), Failure> {
        let is_of_the_core = METHODS_OF_THE_CORE
            .iter()
            .any(|method| method.eq_ignore_ascii_case(name));

        if is_of_the_core || self.class.method(name).is_some() {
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
        domain
            .class(Layer::Domain, &format!("{aggregate}Repository"))
            .and_then(Self::read)
            .ok_or_else(|| {
                missing(&format!(
                    "The action needs {aggregate}Repository, with get({aggregate}Id $id, OwnerId \
                     $ownerId) and save({aggregate} ${}).",
                    words::variable(aggregate)
                ))
            })
    }

    fn read(interface: &DeclaredClass) -> Option<Self> {
        interface.method("save")?;

        match interface.method("get")?.parameters.as_slice() {
            [Some(identifier), Some(owner)] if short_name(owner).ends_with("Id") => Some(Self {
                name: interface.name.clone(),
                identifier: identifier.clone(),
                owner: owner.clone(),
            }),
            _ => None,
        }
    }
}

fn view(domain: &DomainFiles, aggregate: &str) -> Result<String, Failure> {
    let view = domain.class(Layer::Application, &format!("{aggregate}View"));

    view.map(|class| class.name.clone()).ok_or_else(|| {
        missing(&format!(
            "The action needs {aggregate}View in src/{}/Application.",
            domain.name
        ))
    })
}

fn missing(what: &str) -> Failure {
    Failure::refused(format!("{what} Nothing was written."))
}
