use std::collections::BTreeMap;

use super::auth::PACKAGE;
use super::copied_code::{CopiedCode, FILE, Origin};
use super::domain_name::{DomainName, USERS};
use super::migrations::{Migrations, MissingTables};
use super::prepared_files::PreparedFiles;
use crate::failure::Failure;
use crate::file;
use crate::project::Project;

/// What the package delivers, once it belongs to the project.
pub(super) struct NewUsers<'project> {
    project: &'project Project,
    source: String,
    tests: String,
    files: BTreeMap<String, String>,
    tables: MissingTables<'project>,
    origin: Origin,
    copied_code: String,
}

impl<'project> NewUsers<'project> {
    pub(super) fn read(
        project: &'project Project,
        domain: &DomainName,
        tables_of_the_core: MissingTables<'project>,
    ) -> Result<Self, Failure> {
        let migrations = Migrations::new(project);
        let users = migrations.prepare_missing(&["users"], |_| {
            project.stub(PACKAGE, "stubs/project/migrations/create_users.sql")
        })?;
        let otps = migrations.prepare_missing(&["otps"], |_| {
            project.stub(PACKAGE, "stubs/create_otps.sql")
        })?;

        let source = format!("src/{domain}");
        let origin = Origin::of(PACKAGE, project)?;

        Ok(Self {
            project,
            copied_code: CopiedCode::read(project)?.with(&source, &origin),
            source,
            origin,
            tests: format!("tests/{domain}"),
            files: files_of_the_domain(project, domain)?,
            tables: users.and(otps).and(tables_of_the_core),
        })
    }

    pub(super) fn answer(&self) -> String {
        let users = format!(
            "{} and {} are written: your users, their roles and their sign in.\n",
            self.source, self.tests
        );

        users + &self.tables.answer() + &self.origin.answer(&self.source)
    }

    pub(super) fn write(self) -> Result<(), Failure> {
        let mut files = self.files;
        let mut places = vec![self.source, self.tests];

        for table in self.tables.new {
            places.push(table.file.clone());
            files.insert(table.file, table.text);
        }
        // It may exist: the last place is the only one that is never taken back.
        places.push(FILE.to_owned());
        files.insert(FILE.to_owned(), self.copied_code);

        PreparedFiles::write(&self.project.root, &files)?.move_to(&places)
    }
}

fn files_of_the_domain(
    project: &Project,
    domain: &DomainName,
) -> Result<BTreeMap<String, String>, Failure> {
    let delivered = project.package_folder(PACKAGE).join("stubs/project");
    let mut files = BTreeMap::new();

    for parent in ["src", "tests"] {
        let folder = delivered.join(parent).join(USERS);
        file::read_below(&folder, &format!("{parent}/{domain}/"), &mut files)?;
    }

    Ok(files
        .into_iter()
        .map(|(name, text)| (name, in_the_namespace_of(domain, &text)))
        .collect())
}

fn in_the_namespace_of(domain: &DomainName, text: &str) -> String {
    text.replace(&format!("App\\{USERS}"), &format!("App\\{domain}"))
        .replace(
            &format!("App\\Tests\\{USERS}"),
            &format!("App\\Tests\\{domain}"),
        )
}
