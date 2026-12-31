use std::collections::BTreeMap;
use std::fs;
use std::io::ErrorKind;

use super::domain_name::{DomainName, USERS};
use super::migrations::Migrations;
use crate::composer;
use crate::failure::Failure;
use crate::file;
use crate::folder::Folder;
use crate::project::Project;

const PACKAGE: &str = "orbel/auth";
/// Each project that signs its users in has this file, and only one domain has it.
const SIGN_IN_METHODS: &str = "EntryPoints/SignInMethods.php";
const USERS_TABLE: &str = "users";
const CODES_TABLE: &str = "otps";
const CORE_TABLES: [&str; 6] = [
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

/// Composer changes the project, so the refusals come first.
pub(super) fn add(project: &Project, domain: &DomainName) -> Result<String, Failure> {
    let migrations = Migrations::new(project);
    refuse_a_second_domain(project)?;
    refuse_existing_folders(project, domain)?;
    migrations.refuse_existing(USERS_TABLE)?;

    if !project.has_installed(PACKAGE)? {
        composer::require(project, PACKAGE)?;
    }

    write(project, domain)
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

        if project.root.join(&folder).exists() {
            return Err(Failure::refused(format!(
                "{folder} already exists, so nothing was written. Give another name, like: orbel \
                 add auth --domain Members"
            )));
        }
    }

    Ok(())
}

fn write(project: &Project, domain: &DomainName) -> Result<String, Failure> {
    let migrations = Migrations::new(project);
    let files = files_of_the_domain(project, domain)?;
    let mut tables = vec![migrations.prepare_with(
        USERS_TABLE,
        project.stub(PACKAGE, "stubs/project/migrations/create_users.sql")?,
    )?];
    if migrations.file_that_creates(CODES_TABLE)?.is_none() {
        let text = project.stub(PACKAGE, "stubs/create_otps.sql")?;
        tables.push(migrations.prepare_with(CODES_TABLE, text)?);
    }
    tables.extend(migrations.prepare_missing(&CORE_TABLES)?);

    let mut answer = format!(
        "src/{domain} and tests/{domain} are written: your users, their roles and their sign in.\n"
    );
    for table in tables {
        answer += &table.write()?;
    }
    for (name, text) in files {
        Folder::new(&project.root).write(&name, &text)?;
    }

    Ok(answer + NEXT_STEPS)
}

fn files_of_the_domain(
    project: &Project,
    domain: &DomainName,
) -> Result<BTreeMap<String, String>, Failure> {
    let delivered = project.package_folder(PACKAGE).join("stubs/project");
    let mut files = BTreeMap::new();

    for parent in ["tests", "src"] {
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
