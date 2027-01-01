use super::jwt;
use super::setting_files::{EXAMPLE, SettingFiles};
use crate::composer;
use crate::failure::Failure;
use crate::project::Project;
use crate::settings::Setting;

const PACKAGE: &str = "orbel/mcp";
pub(crate) const ADDRESS: &str = "PUBLIC_URL";

const NEXT_STEP: &str = "\
orbel/mcp is installed. An AI connects to /mcp, on the address of your API.
It only uses the addresses that have a sentence for it, at the end of their line in \
src/<Domain>/EntryPoints/<Name>Routes.php, like:
->tool('Places an order for the person who is signed in.')
Each call goes through the same checks as the address itself.
";

pub(super) fn install(project: &Project) -> Result<String, Failure> {
    let needs_address = needs_address(project, &SettingFiles::read(project)?)?;

    if !project.has_installed(PACKAGE)? {
        composer::require(project, PACKAGE)?;
    } else if !needs_address {
        return Err(Failure::refused(format!(
            "{PACKAGE} is already installed, so nothing was written."
        )));
    }

    // Composer takes time, and the project can change meanwhile.
    let settings = SettingFiles::read(project)?;
    if !self::needs_address(project, &settings)? {
        return Ok(NEXT_STEP.to_owned());
    }
    settings.add(&empty_address())?;

    Ok(answer_about_the_address() + NEXT_STEP)
}

fn needs_address(project: &Project, settings: &SettingFiles<'_>) -> Result<bool, Failure> {
    Ok(project.has_installed(jwt::PACKAGE)? && !settings.example_names(ADDRESS))
}

/// When `orbel add mcp` came first, `orbel add jwt` writes the address.
pub(super) fn missing_address_for_jwt(
    project: &Project,
    settings: &SettingFiles<'_>,
) -> Result<Option<Setting>, Failure> {
    let is_missing = project.has_installed(PACKAGE)? && !settings.example_names(ADDRESS);

    Ok(is_missing.then(empty_address))
}

/// A server refuses to start without a value, when the one of a machine would mislead an AI.
fn empty_address() -> Setting {
    Setting::new(ADDRESS, "")
}

pub(super) fn answer_about_the_address() -> String {
    format!(
        "{ADDRESS} is in {EXAMPLE}, without a value: on your machine, orbel gives it. \
         In the settings of your server, write the address of your API, like \
         https://api.example.com.\n"
    )
}

/// With the accounts of another service, the package tells an AI where a person signs in.
pub(crate) fn uses_address(project: &Project) -> Result<bool, Failure> {
    Ok(project.has_installed(PACKAGE)? && project.has_installed(jwt::PACKAGE)?)
}
