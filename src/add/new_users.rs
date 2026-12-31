use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;

use super::auth::PACKAGE;
use super::domain_name::{DomainName, USERS};
use super::migrations::{Migrations, NewMigration};
use crate::failure::Failure;
use crate::file;
use crate::folder::Folder;
use crate::project::Project;

/// What the package delivers, once it belongs to the project.
pub(super) struct NewUsers<'project> {
    project: &'project Project,
    source: String,
    tests: String,
    files: BTreeMap<String, String>,
    tables: Vec<NewMigration<'project>>,
}

impl<'project> NewUsers<'project> {
    pub(super) fn read(
        project: &'project Project,
        domain: &DomainName,
        tables_of_the_core: Vec<NewMigration<'project>>,
    ) -> Result<Self, Failure> {
        let migrations = Migrations::new(project);
        let mut tables = Vec::new();

        for (table, stub) in [
            ("users", "stubs/project/migrations/create_users.sql"),
            ("otps", "stubs/create_otps.sql"),
        ] {
            tables.push(migrations.prepare_with(table, project.stub(PACKAGE, stub)?)?);
        }
        tables.extend(tables_of_the_core);

        Ok(Self {
            project,
            source: format!("src/{domain}"),
            tests: format!("tests/{domain}"),
            files: files_of_the_domain(project, domain)?,
            tables,
        })
    }

    pub(super) fn answer(&self) -> String {
        let mut answer = format!(
            "{} and {} are written: your users, their roles and their sign in.\n",
            self.source, self.tests
        );
        answer.extend(self.tables.iter().map(NewMigration::answer));

        answer
    }

    /// A half of a domain would stop the next try.
    pub(super) fn write(&self) -> Result<(), Failure> {
        self.write_all().or_else(|failure| {
            self.delete()?;
            Err(failure)
        })
    }

    fn write_all(&self) -> Result<(), Failure> {
        let root = Folder::new(&self.project.root);

        for table in &self.tables {
            table.create()?;
        }
        for (name, text) in &self.files {
            root.write(name, text)?;
        }

        Ok(())
    }

    fn delete(&self) -> Result<(), Failure> {
        for folder in [&self.source, &self.tests] {
            match fs::remove_dir_all(self.project.root.join(folder)) {
                Err(error) if !is_missing(error.kind()) => {
                    return Err(Failure::during(format!("Cannot delete {folder}"))(error));
                }
                _ => {}
            }
        }

        self.tables.iter().try_for_each(NewMigration::delete)
    }
}

fn is_missing(error: ErrorKind) -> bool {
    matches!(error, ErrorKind::NotFound | ErrorKind::NotADirectory)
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
