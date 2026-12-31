mod question;

use std::collections::BTreeMap;

use question::{Kind, Question};

use super::aggregate;
use super::changes::Changes;
use super::domain_files::DomainFiles;
use super::routes::{ClassMethod, NewRoute, Routes};
use super::{taken_names, words};
use crate::check::php_code::short_name;
use crate::check::source_file::Layer;
use crate::failure::Failure;
use crate::project::Project;
use crate::project::php_file::{DeclaredClass, PhpFile};

const CALLER: &str = "Orbel\\Application\\Caller";
const LIST_OF: &str = "Orbel\\Domain\\ListOf";
const OVERRIDE: &str = "Override";
const PAGE: &str = "Orbel\\Application\\Page";
const PAGE_REQUEST: &str = "Orbel\\Application\\PageRequest";

/// Everything that a new method of `InvoiceQueries` names.
struct NewQuery<'domain> {
    name: &'domain str,
    domain: &'domain str,
    question: Question,
    /// The complete name of `InvoiceId`.
    identifier: &'domain str,
    /// The complete name of the class that the method returns.
    view: String,
    contract: &'domain PhpFile,
    sql: &'domain PhpFile,
    route: NewRoute<'domain>,
}

pub(super) fn make(project: &Project, name: &str, files: &DomainFiles) -> Result<String, Failure> {
    let query = NewQuery::of(name, Question::read(name, files)?, files)?;

    query.changes()?.write(project)?;

    Ok(query.answer())
}

impl<'domain> NewQuery<'domain> {
    fn of(
        name: &'domain str,
        question: Question,
        domain: &'domain DomainFiles,
    ) -> Result<Self, Failure> {
        let aggregate = &question.aggregate;
        let contract = file(domain, Layer::Application, &format!("{aggregate}Queries"))?;
        let class = main_class(contract)?;
        refuse_the_same_method(class, name)?;
        let view = match question.kind {
            Kind::One => new_view(domain, name)?,
            Kind::List => aggregate::view(domain, aggregate, "method")?,
        };
        let method = ClassMethod {
            class: &class.name,
            name,
        };

        Ok(Self {
            name,
            domain: &domain.name,
            identifier: &main_class(file(domain, Layer::Domain, &format!("{aggregate}Id"))?)?.name,
            view,
            contract,
            sql: file(
                domain,
                Layer::Infrastructure,
                &format!("Sql{aggregate}Queries"),
            )?,
            route: Routes::of(domain)?.new_query(question.path.clone(), method)?,
            question,
        })
    }

    fn changes(&self) -> Result<Changes, Failure> {
        Ok(Changes {
            new: self.new_files(),
            changed: vec![self.new_contract()?, self.new_sql()?, self.route.write()?],
        })
    }

    fn new_files(&self) -> BTreeMap<String, String> {
        let test = (self.test(), self.fill(include_str!("query/test.php.stub")));
        let view = (self.question.kind == Kind::One).then(|| {
            (
                self.view_file(),
                self.fill(include_str!("query/view.php.stub")),
            )
        });

        view.into_iter().chain([test]).collect()
    }

    fn new_contract(&self) -> Result<PhpFile, Failure> {
        let method = self.fill(self.question.kind.contract());

        match self.question.kind {
            Kind::One => with_method(self.contract, &self.received(), &method),
            Kind::List => {
                let classes = [&self.received()[..], &[LIST_OF, &self.view]].concat();

                with_method(self.contract, &classes, &method)
            }
        }
    }

    fn new_sql(&self) -> Result<PhpFile, Failure> {
        let classes = [&self.received()[..], &[OVERRIDE]].concat();

        with_method(self.sql, &classes, &self.fill(self.question.kind.sql()))
    }

    /// The classes that the head of the method names.
    fn received(&self) -> [&str; 3] {
        match self.question.kind {
            Kind::One => [CALLER, self.identifier, &self.view],
            Kind::List => [CALLER, PAGE, PAGE_REQUEST],
        }
    }

    fn fill(&self, text: &str) -> String {
        let aggregate = &self.question.aggregate;
        let [seen, hidden] = match self.question.kind {
            Kind::One => ["200", "404"],
            Kind::List => ["what is theirs", "an empty list"],
        };

        text.replace("{Domain}", self.domain)
            .replace("{query}", self.name)
            .replace("{Query}", &words::capitalized(self.name))
            .replace("{Name}", aggregate)
            .replace("{name}", &words::variable(aggregate))
            .replace("{View}", short_name(&self.view))
            .replace("{identifier}", self.identifier)
            .replace("{path}", &self.route.path)
            .replace("{seen}", seen)
            .replace("{hidden}", hidden)
    }

    fn view_file(&self) -> String {
        format!(
            "src/{}/Application/{}.php",
            self.domain,
            short_name(&self.view)
        )
    }

    fn test(&self) -> String {
        format!(
            "tests/{}/EntryPoints/{}Test.php",
            self.domain,
            words::capitalized(self.name)
        )
    }

    fn answer(&self) -> String {
        let view = match self.question.kind {
            Kind::One => format!(
                "{} is written. Add the fields that the client sees.\n",
                self.view_file()
            ),
            Kind::List => format!("It shows each one with {}.\n", short_name(&self.view)),
        };

        format!(
            "{} and {} have a new method: {}(). It refuses to run until you write its SQL.\n\
             {view}\
             {} has a new line: {}\n\
             {} has two tests for you to write.\n",
            self.contract.path,
            self.sql.path,
            self.name,
            self.route.file_path(),
            self.route.line,
            self.test()
        )
    }
}

fn new_view(domain: &DomainFiles, name: &str) -> Result<String, Failure> {
    let view = name.trim_start_matches("get").to_owned() + "View";
    let other = domain
        .in_layer(Layer::Application)
        .find(|file| file.name() == view);

    match other {
        Some(file) => Err(taken_names::already_there(&file.path)),
        None => Ok(format!("App\\{}\\Application\\{view}", domain.name)),
    }
}

fn file<'domain>(
    domain: &'domain DomainFiles,
    layer: Layer,
    name: &str,
) -> Result<&'domain PhpFile, Failure> {
    domain.file(layer, name)?.ok_or_else(|| {
        aggregate::missing(&format!("The method needs {name} in src/{}.", domain.name))
    })
}

fn main_class(file: &PhpFile) -> Result<&DeclaredClass, Failure> {
    file.main_class().ok_or_else(|| file.refused_method())
}

fn refuse_the_same_method(class: &DeclaredClass, name: &str) -> Result<(), Failure> {
    if class.method(name).is_some() {
        return Err(Failure::refused(format!(
            "{} already has the method {name}(), so nothing was written. Give another name.",
            class.short_name()
        )));
    }

    Ok(())
}

fn with_method(file: &PhpFile, classes: &[&str], method: &str) -> Result<PhpFile, Failure> {
    let class = main_class(file)?;
    let with_classes = classes.iter().try_fold(None::<PhpFile>, |changed, name| {
        changed.as_ref().unwrap_or(file).with_class(name).map(Some)
    });

    with_classes
        .flatten()
        .and_then(|file| file.with_method(&class.name, method))
        .ok_or_else(|| file.refused_method())
}
