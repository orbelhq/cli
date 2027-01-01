mod choice;
mod first_settings;
mod options;
mod project_name;
mod skeleton;

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use first_settings::FirstSettings;
use options::Options;
use skeleton::Skeleton;

use crate::failure::Failure;
use crate::folder::file;
use crate::project::Project;
use crate::watchdog::interruption::Interruption;
use crate::{add, ai, composer};

const USERS: &str = "orbel/auth";

pub(crate) fn create(words: &[OsString]) -> Result<String, Failure> {
    let options = Options::parse(words)?;
    let parent = env::current_dir().map_err(Failure::during("Cannot read the current folder"))?;
    let new_project = NewProject {
        root: parent.join(options.name.as_str()),
        parent,
        options,
        interruption: Interruption::listen()?,
    };
    new_project.reserve_folder()?;

    new_project
        .fill()
        .map_err(|failure| failure.and(new_project.delete()))
}

/// Only a command that is killed leaves a folder that is not complete.
struct NewProject {
    parent: PathBuf,
    root: PathBuf,
    options: Options,
    interruption: Interruption,
}

impl NewProject {
    fn reserve_folder(&self) -> Result<(), Failure> {
        let name = &self.options.name;

        fs::create_dir(&self.root).map_err(|error| match error.kind() {
            ErrorKind::AlreadyExists => Failure::refused(format!(
                "{name} already exists here, so nothing was written. Give another name."
            )),
            _ => Failure::during(format!("Cannot create {name}"))(error),
        })
    }

    /// Composer can delete the folder itself when it stops.
    fn delete(&self) -> Result<(), Failure> {
        file::accept_absence(file::delete_folder(&self.root)).map_err(Failure::during(format!(
            "Cannot delete {}, which is not complete",
            self.options.name
        )))
    }

    fn fill(&self) -> Result<String, Failure> {
        self.copy_skeleton()?;
        skeleton::remove_what_presents_orbel(&self.root)?;
        let settings = self.write_settings()?;
        self.install_packages()?;

        let project = Project::open(&self.root)?;
        ai::sync(&project)?;
        let next_steps = if self.options.has_users {
            add::add(&project, &["auth".into()])?
        } else {
            "Then start it: orbel start\n".to_owned()
        };

        Ok(format!(
            "{settings}{name} is ready. Go to its folder: cd {name}\n{next_steps}",
            name = self.options.name
        ))
    }

    fn copy_skeleton(&self) -> Result<(), Failure> {
        let Skeleton { package, versions } = Skeleton::of(self.options.language);
        let options = ["--no-interaction", "--no-install", "--remove-vcs"];
        let words = [
            &["create-project"],
            &options[..],
            &[package, self.options.name.as_str(), versions],
        ];

        self.run_composer(&self.parent, &words.concat())
    }

    fn install_packages(&self) -> Result<(), Failure> {
        let users = composer::package_of_orbel(USERS);
        let words: &[_] = if self.options.has_users {
            &["require", "--no-interaction", &users]
        } else {
            &["install", "--no-interaction"]
        };

        self.run_composer(&self.root, words)
    }

    fn run_composer(&self, folder: &Path, words: &[&str]) -> Result<(), Failure> {
        let name = &self.options.name;
        let has_succeeded = composer::run(folder, words, || self.interruption.is_received())?;

        if self.interruption.is_received() {
            return Err(Failure::refused(format!(
                "Stopped. {name} was not created."
            )));
        }

        has_succeeded.then_some(()).ok_or_else(|| {
            Failure::refused(format!(
                "Composer stopped, so {name} was not created. Correct what it says above, then \
                 try again."
            ))
        })
    }

    fn write_settings(&self) -> Result<String, Failure> {
        let Options {
            name,
            services,
            uses_docker,
            ..
        } = &self.options;
        let settings = if *uses_docker {
            FirstSettings::in_docker(&self.root, services)?
        } else {
            FirstSettings::on_this_machine(&name.to_database(), services)
        };
        settings.write(&self.root)?;

        Ok(settings.answer())
    }
}
