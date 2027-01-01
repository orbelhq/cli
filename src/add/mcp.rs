use super::jwt;
use super::setting_files::{SettingFiles, added};
use crate::composer;
use crate::failure::Failure;
use crate::project::Project;
use crate::settings::Setting;

const PACKAGE: &str = "orbel/mcp";
pub(crate) const ADDRESS: &str = "PUBLIC_URL";

const NEXT_STEP: &str = "\
orbel/mcp is installed. An AI like Claude connects to /mcp, on the address of your API.
It only uses the addresses that have a sentence for it, at the end of their line in \
src/<Domain>/EntryPoints/<Name>Routes.php, like:
->tool('Places an order for the person who is signed in.')
";

pub(super) fn install(project: &Project) -> Result<String, Failure> {
    let missing = missing_address(project, &SettingFiles::read(project)?)?;

    if !project.has_installed(PACKAGE)? {
        composer::require(project, PACKAGE)?;
    } else if missing.is_none() {
        return Err(Failure::refused(format!(
            "{PACKAGE} is already installed, so nothing was written."
        )));
    }

    // Composer takes time, and the project can change meanwhile.
    let settings = SettingFiles::read(project)?;
    let Some(address) = missing_address(project, &settings)? else {
        return Ok(NEXT_STEP.to_owned());
    };
    settings.add(&address)?;

    Ok(answer_about(&address) + NEXT_STEP)
}

/// With the accounts of another service, an AI reads there where a person signs in.
fn missing_address(
    project: &Project,
    settings: &SettingFiles<'_>,
) -> Result<Option<Setting>, Failure> {
    let has_jwt = project.has_installed(jwt::PACKAGE)?;

    Ok(has_jwt.then(|| local_address(settings)).flatten())
}

/// When `orbel add mcp` came first, `orbel add jwt` writes the address.
pub(super) fn missing_address_for_jwt(
    project: &Project,
    settings: &SettingFiles<'_>,
) -> Result<Option<Setting>, Failure> {
    let has_mcp = project.has_installed(PACKAGE)?;

    Ok(has_mcp.then(|| local_address(settings)).flatten())
}

/// `None` when the project already has one.
fn local_address(settings: &SettingFiles<'_>) -> Option<Setting> {
    let port = settings.example_value("PORT").unwrap_or("8000");

    (!settings.example_says(ADDRESS))
        .then(|| Setting::new(ADDRESS, format!("http://localhost:{port}")))
}

pub(super) fn answer_about(address: &Setting) -> String {
    added(address)
        + "On a server, PUBLIC_URL is the address that people use, like \
           https://api.example.com.\n"
}
