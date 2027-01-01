mod database;
mod deploy_files;
mod extensions;
mod server_settings;

use std::path::Path;

use database::Database;
use deploy_files::Deployment;
use extensions::extensions_of;
use server_settings::ServerSettings;

use super::project_name::unique_name;
use super::service::Service;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::folder::prepared_files::PreparedFiles;

const FOLDER: &str = "deploy";
const NEXT_STEPS: &str = "\
Write the address of your API in deploy/compose.yaml, in the place of api.example.com, and read \
each line of deploy/api.env.
Your server needs Docker, with Compose 2.30 or later, and the code of your project.
Git does not keep the files deploy/*.env, which hold the passwords: copy them to the server \
yourself, and keep them in a safe place.
Then, in the folder deploy of the server:
docker compose build
docker compose run --rm migrate
docker compose up --detach
For each new version, first copy the database with this line, then type the three others again:
docker compose run --rm backup backup
";

pub(super) fn init(root: &Path, used: &[Service]) -> Result<String, Failure> {
    refuse_an_existing_folder(root)?;

    let database = Database::among(used);
    let others = used.iter().copied().filter(|used| !used.is_database());
    let deployment = Deployment {
        name: unique_name(root)?,
        extensions: extensions_of(root)?,
        settings: ServerSettings::new(root, database, used)?,
        others: others.collect(),
        database,
    };
    PreparedFiles::write(root, &deployment.files())?
        .keep_secret(&deployment.settings.names())?
        .move_to_new(&[FOLDER.to_owned()])?;

    let data = if used.iter().any(|service| service.is_database()) {
        ""
    } else {
        "On the server, the database is PostgreSQL, and the data of your SQLite file does not \
         follow.\n"
    };

    Ok(format!(
        "{FOLDER}/ is written, to run your API on a server with Docker. Nothing is online \
         yet.\n{data}{NEXT_STEPS}"
    ))
}

fn refuse_an_existing_folder(root: &Path) -> Result<(), Failure> {
    if Folder::new(root).may_lead_outside(FOLDER) || root.join(FOLDER).exists() {
        return Err(Failure::refused(format!(
            "{FOLDER}/ is already there, so nothing was written."
        )));
    }

    Ok(())
}
