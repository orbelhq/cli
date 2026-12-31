use std::fs;
use std::io::ErrorKind;

use super::copied_code::CopiedCode;
use super::domain_name::DomainName;
use super::migrations::{Migrations, MissingTables};
use super::new_users::NewUsers;
use crate::composer;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;

pub(super) const PACKAGE: &str = "orbel/auth";
/// Each project that signs its users in has this file, and only one domain has it.
const SIGN_IN_METHODS: &str = "EntryPoints/SignInMethods.php";
const TABLES_OF_THE_CORE: [&str; 6] = [
    "user_sessions",
    "session_revocations",
    "session_store",
    "pending_sign_ins",
    "mfa_enrollments",
    "background_jobs",
];
const NEXT_STEPS: &str = "\
Now start the project, then create the first user. Its temporary password is shown once.
orbel start
orbel run CreateUser email=you@example.com role=admin
";

pub(super) fn add(project: &Project, domain: &DomainName) -> Result<String, Failure> {
    let tables = prepare_the_tables_of_the_core(project, domain)?;

    if project.has_installed(PACKAGE)? {
        return write(project, domain, tables);
    }
    composer::require(project, PACKAGE)?;

    // Composer takes time, and the project can change meanwhile.
    write(
        project,
        domain,
        prepare_the_tables_of_the_core(project, domain)?,
    )
}

/// Every refusal is here, before Composer changes the project.
fn prepare_the_tables_of_the_core<'project>(
    project: &'project Project,
    domain: &DomainName,
) -> Result<MissingTables<'project>, Failure> {
    refuse_a_second_domain(project)?;
    refuse_existing_folders(project, domain)?;
    CopiedCode::read(project)?;
    let migrations = Migrations::new(project);
    migrations.refuse_a_link()?;

    migrations.prepare_missing(&TABLES_OF_THE_CORE, |table| project.migration_stub(table))
}

fn write(
    project: &Project,
    domain: &DomainName,
    tables: MissingTables<'_>,
) -> Result<String, Failure> {
    let users = NewUsers::read(project, domain, tables)?;
    let answer = users.answer() + NEXT_STEPS;
    users.write()?;

    Ok(answer)
}

fn refuse_a_second_domain(project: &Project) -> Result<(), Failure> {
    let failure = || Failure::during("Cannot read src");
    let domains = match fs::read_dir(project.root.join("src")) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
        domains => domains.map_err(failure())?,
    };

    for domain in domains {
        let domain = domain.map_err(failure())?;

        if domain.path().join(SIGN_IN_METHODS).exists() {
            return Err(Failure::refused(format!(
                "The users of this project are already in src/{}, so nothing was written.",
                domain.file_name().to_string_lossy()
            )));
        }
    }

    Ok(())
}

fn refuse_existing_folders(project: &Project, domain: &DomainName) -> Result<(), Failure> {
    for parent in ["src", "tests"] {
        let folder = format!("{parent}/{domain}");

        if Folder::new(&project.root).may_lead_outside(&folder) {
            return Err(Failure::refused(format!(
                "{folder} is a link, so it stays as it is."
            )));
        }

        match fs::metadata(project.root.join(&folder)) {
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => {
                return Err(Failure::during(format!("Cannot write {folder}"))(error));
            }
            Ok(_) => {
                return Err(Failure::refused(format!(
                    "{folder} already exists, so nothing was written. Give another name, like: \
                     orbel add auth --domain Members"
                )));
            }
        }
    }

    Ok(())
}
