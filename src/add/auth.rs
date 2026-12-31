mod countries;
mod domain_name;
mod end_of_file;
mod new_methods;
mod new_users;
mod options;
mod package;
pub(crate) mod package_tables;
mod requested_methods;
mod sign_in_method;
mod sign_in_methods_file;

use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;

use domain_name::DomainName;
use new_methods::NewMethods;
use new_users::NewUsers;
use options::Options;
use package::{Package, PackageCode};
use requested_methods::RequestedMethods;
use sign_in_method::SignInMethod;
use sign_in_methods_file::SignInMethodsFile;

use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;
use crate::project::copied_code::CopiedCode;
use crate::project::migrations::{Migrations, MissingTables};

const PACKAGE: &str = "orbel/auth";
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

/// `None` when the options are not written as the help says.
pub(super) fn add(project: &Project, options: &[OsString]) -> Result<Option<String>, Failure> {
    let Some(Options {
        domain,
        methods,
        code,
    }) = Options::parse(options)?
    else {
        return Ok(None);
    };
    let package = Package { project, code };
    package.refuse()?;
    let Some(existing) = domain_of_the_users(project)? else {
        let domain = domain.unwrap_or_else(DomainName::of_the_users);

        return add_users(&package, &domain, methods).map(Some);
    };
    let is_the_same = domain.is_none_or(|domain| domain.to_string() == existing);

    let has_no_method = methods.methods.is_empty();

    if !is_the_same || (has_no_method && code == PackageCode::InVendor) {
        return Err(already_in(&existing));
    }
    if has_no_method {
        package.install()?;

        return package.copy().map(Some);
    }

    add_methods(&package, &existing, methods).map(Some)
}

fn add_methods(
    package: &Package<'_>,
    domain: &str,
    mut requested: RequestedMethods,
) -> Result<String, Failure> {
    let project = package.project;
    let file = SignInMethodsFile::read(project, domain)?;
    Migrations::new(project).refuse_a_link()?;
    refuse_what_is_there(project, &file, &requested)?;

    if !file.has(SignInMethod::SmsOtp) {
        requested = requested.with_countries()?;
    }
    file.with(&requested)?;
    package.install()?;

    NewMethods::read(project, domain, &requested)?;
    let copied = package.copy()?;

    // Composer takes time, and the project can change meanwhile.
    let new = NewMethods::read(project, domain, &requested)?;
    let answer = new.answer() + &copied;
    new.write()?;

    Ok(answer)
}

fn refuse_what_is_there(
    project: &Project,
    file: &SignInMethodsFile,
    requested: &RequestedMethods,
) -> Result<(), Failure> {
    let has_every_line = requested.methods.iter().all(|method| file.has(*method));

    if !has_every_line || !package_tables::are_there(project, &requested.methods)? {
        return Ok(());
    }

    Err(Failure::refused(
        "SignInMethods.php already has these ways to sign in, and migrations/ has their tables, \
         so nothing was written.",
    ))
}

fn add_users(
    package: &Package<'_>,
    domain: &DomainName,
    requested: RequestedMethods,
) -> Result<String, Failure> {
    let project = package.project;
    prepare_the_tables_of_the_core(project, domain)?;
    let requested = requested.with_countries()?;
    package.install()?;

    // Composer takes time, and the project can change meanwhile.
    let tables = prepare_the_tables_of_the_core(project, domain)?;
    let users = NewUsers::read(project, domain, &requested, tables)?;
    let answer = users.answer() + &package.copy()? + NEXT_STEPS;
    users.write()?;

    Ok(answer)
}

/// Every refusal is here, before Composer changes the project.
fn prepare_the_tables_of_the_core<'project>(
    project: &'project Project,
    domain: &DomainName,
) -> Result<MissingTables<'project>, Failure> {
    domain_of_the_users(project)?.map_or(Ok(()), |existing| Err(already_in(&existing)))?;
    refuse_existing_folders(project, domain)?;
    CopiedCode::read(&project.root)?;
    let migrations = Migrations::new(project);
    migrations.refuse_a_link()?;

    migrations.prepare_missing(&TABLES_OF_THE_CORE, |table| project.migration_stub(table))
}

fn already_in(domain: &str) -> Failure {
    Failure::refused(format!(
        "The users of this project are already in src/{domain}, so nothing was written."
    ))
}

fn domain_of_the_users(project: &Project) -> Result<Option<String>, Failure> {
    let failure = || Failure::during("Cannot read src");
    let domains = match fs::read_dir(project.root.join("src")) {
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        domains => domains.map_err(failure())?,
    };

    for domain in domains {
        let domain = domain.map_err(failure())?;

        if domain.path().join(sign_in_methods_file::FILE).exists() {
            return Ok(Some(domain.file_name().to_string_lossy().into_owned()));
        }
    }

    Ok(None)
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
