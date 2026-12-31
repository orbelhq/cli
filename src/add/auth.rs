use std::fs;
use std::io::ErrorKind;

use super::domain_name::DomainName;
use super::migrations::Migrations;
use super::new_users::NewUsers;
use crate::composer;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;

pub(super) const PACKAGE: &str = "orbel/auth";
/// Each project that signs its users in has this file, and only one domain has it.
const SIGN_IN_METHODS: &str = "EntryPoints/SignInMethods.php";
const PACKAGE_TABLES: [&str; 2] = ["users", "otps"];
const SESSION_TABLES: [&str; 5] = [
    "user_sessions",
    "session_revocations",
    "session_store",
    "pending_sign_ins",
    "mfa_enrollments",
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
    for table in PACKAGE_TABLES.iter().chain(&SESSION_TABLES) {
        migrations.refuse_existing(table)?;
    }
    let mut tables = migrations.prepare_missing(&SESSION_TABLES)?;
    tables.extend(migrations.prepare_missing(&["background_jobs"])?);

    if !project.has_installed(PACKAGE)? {
        composer::require(project, PACKAGE)?;
    }

    let users = NewUsers::read(project, domain, tables)?;
    users.write()?;

    Ok(users.answer() + NEXT_STEPS)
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
