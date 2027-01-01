use std::collections::BTreeMap;

use super::requested_methods::RequestedMethods;
use super::sign_in_methods_file::{self, SignInMethodsFile};
use super::{PACKAGE, package_tables};
use crate::add::domain_name::{DomainName, USERS};
use crate::failure::Failure;
use crate::folder::file;
use crate::folder::prepared_files::PreparedFiles;
use crate::project::Project;
use crate::project::copied_code::{CopiedCode, FILE, Origin};
use crate::project::migrations::{Migrations, MissingTables};
use crate::project::php_file::imports;

/// What the package delivers, once it belongs to the project.
pub(super) struct NewUsers<'project> {
    project: &'project Project,
    source: String,
    tests: String,
    files: BTreeMap<String, String>,
    sign_in_methods: String,
    tables: MissingTables<'project>,
    origin: Origin,
}

impl<'project> NewUsers<'project> {
    pub(super) fn read(
        project: &'project Project,
        domain: &DomainName,
        requested: &RequestedMethods,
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
        let mut files = files_of_the_domain(project, domain)?;
        let sign_in_methods = with_methods(&source, requested, &mut files)?;

        Ok(Self {
            project,
            source,
            origin,
            tests: format!("tests/{domain}"),
            files,
            sign_in_methods,
            tables: users
                .and(otps)
                .and(tables_of_the_core)
                .and(package_tables::missing_for(project, &requested.methods)?),
        })
    }

    pub(super) fn answer(&self) -> String {
        let users = format!(
            "{} and {} are written: your users, their roles and their sign in.\n",
            self.source, self.tests
        );

        users + &self.sign_in_methods + &self.tables.answer() + &self.origin.answer(&self.source)
    }

    pub(super) fn write(self) -> Result<(), Failure> {
        let root = &self.project.root;
        let copied_code = CopiedCode::read(root)?.with(&self.source, &self.origin);
        let mut files = self.files;
        let mut places = self.tables.move_into(&mut files);
        places.extend([self.source, self.tests]);
        files.insert(FILE.to_owned(), copied_code);

        PreparedFiles::write(root, &files)?.move_to(&places, &[FILE])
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

/// What the terminal says of the new lines.
fn with_methods(
    source: &str,
    requested: &RequestedMethods,
    files: &mut BTreeMap<String, String>,
) -> Result<String, Failure> {
    let path = format!("{source}/{}", sign_in_methods_file::FILE);
    let text = files.remove(&path).unwrap_or_default();
    let file = SignInMethodsFile::parse(path, text)?.with(requested)?;
    let answer = file.answer();
    files.insert(file.path, file.text);

    Ok(answer)
}

fn in_the_namespace_of(domain: &DomainName, text: &str) -> String {
    let text = text
        .replace(&format!("App\\{USERS}"), &format!("App\\{domain}"))
        .replace(
            &format!("App\\Tests\\{USERS}"),
            &format!("App\\Tests\\{domain}"),
        );

    imports::in_order(&text)
}
