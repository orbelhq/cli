mod options;
mod service;

use std::collections::BTreeMap;
use std::ffi::OsString;

use options::Options;
use service::{Audience, Issuer};

use super::auth;
use super::mcp;
use super::setting_files::{EXAMPLE, SettingFiles, added};
use crate::composer;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::folder::prepared_files::PreparedFiles;
use crate::project::{Project, domains};
use crate::settings::Setting;

pub(super) const PACKAGE: &str = "orbel/jwt";
pub(crate) const FILE: &str = "EntryPoints/OutsideAccounts.php";
/// The package gives a value to this name in the tests of a project.
const ADDRESS: &str = "COMPANY_LOGIN_URL";

const NEXT_STEP: &str = "\
Now send its token with each request: Authorization: Bearer <token>. Only the public addresses \
do not ask for it.
";

/// `None` when the options are not written as the help says.
pub(super) fn add(project: &Project, words: &[OsString]) -> Result<Option<String>, Failure> {
    Options::parse(words)?
        .map(|options| declare(project, options))
        .transpose()
}

fn declare(project: &Project, options: Options) -> Result<String, Failure> {
    let Options {
        issuer,
        audience,
        domain,
    } = options;
    let path = format!("src/{domain}/{FILE}");
    refuse_what_is_there(project, &path)?;

    let issuer = issuer.map_or_else(Issuer::ask, Ok)?;
    SettingFiles::read(project)?.refuse_another_value(ADDRESS, issuer.as_str())?;
    let audience = audience.map_or_else(Audience::ask, Ok)?;

    if !project.has_installed(PACKAGE)? {
        composer::require(project, PACKAGE)?;
    }

    // Composer takes time, and the project can change meanwhile.
    refuse_what_is_there(project, &path)?;
    let setting = write(
        project,
        &issuer,
        BTreeMap::from([(path.clone(), file_for(&audience))]),
    )?;

    Ok(format!(
        "{setting}{path} is written: your API accepts the accounts of this service.\n{NEXT_STEP}"
    ))
}

fn refuse_what_is_there(project: &Project, path: &str) -> Result<(), Failure> {
    refuse_other_accounts(project)?;

    Folder::new(&project.root).refuse_a_link(path)
}

fn file_for(audience: &Audience) -> String {
    format!(
        "<?php\n\ndeclare(strict_types=1);\n\nuse Orbel\\Jwt\\OutsideAccounts;\n\n\
         OutsideAccounts::from('{ADDRESS}', audience: {});\n",
        audience.to_php()
    )
}

/// Answers what it did of the addresses, which can already be in the example.
fn write(
    project: &Project,
    issuer: &Issuer,
    mut files: BTreeMap<String, String>,
) -> Result<String, Failure> {
    let settings = SettingFiles::read(project)?;
    settings.refuse_another_value(ADDRESS, issuer.as_str())?;
    let new: Vec<_> = files.keys().cloned().collect();

    let of_the_service =
        (!settings.example_says(ADDRESS)).then(|| Setting::new(ADDRESS, issuer.as_str()));
    let of_the_api = mcp::missing_address_for_jwt(project, &settings)?;

    if of_the_service.is_none() && of_the_api.is_none() {
        PreparedFiles::write(&project.root, &files)?.move_to_new(&new)?;

        return Ok(String::new());
    }
    files.insert(
        EXAMPLE.to_owned(),
        settings.example_with(of_the_service.iter().chain(&of_the_api)),
    );
    PreparedFiles::write(&project.root, &files)?.move_to(&new, &[EXAMPLE])?;

    let answers = [
        of_the_service.as_ref().map(added),
        of_the_api.map(|_| mcp::answer_about_the_address()),
    ];

    Ok(answers.into_iter().flatten().collect())
}

/// A project accepts the accounts of one service, or has its own.
fn refuse_other_accounts(project: &Project) -> Result<(), Failure> {
    if let Some(domain) = domains::domain_that_has(project, FILE)? {
        return Err(Failure::refused(format!(
            "src/{domain}/{FILE} already names a service, so nothing was written. A project \
             accepts only one."
        )));
    }

    auth::domain_of_the_users(project)?.map_or(Ok(()), |domain| {
        Err(Failure::refused(format!(
            "This project has its own users in src/{domain}, so it cannot accept those of another \
             service. Nothing was written."
        )))
    })
}
