use crate::docker::service::Service;
use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;
use crate::settings::{Setting, value_of, with_setting};

pub(super) const EXAMPLE: &str = ".env.example";
const LOCAL: &str = ".env";

/// `orbel start` copies to `.env` the settings of the example that it does not have.
pub(super) struct SettingFiles<'project> {
    project: &'project Project,
    example: String,
    local: String,
}

impl<'project> SettingFiles<'project> {
    pub(super) fn read(project: &'project Project) -> Result<Self, Failure> {
        let folder = Folder::new(&project.root);

        if folder.may_lead_outside(EXAMPLE) {
            return Err(Failure::refused(format!(
                "{EXAMPLE} is a link, so it stays as it is."
            )));
        }

        Ok(Self {
            project,
            example: folder.read(EXAMPLE)?.unwrap_or_default(),
            local: folder.read(LOCAL)?.unwrap_or_default(),
        })
    }

    pub(super) fn example_says(&self, name: &str) -> bool {
        self.example_value(name).is_some()
    }

    /// With a value or without.
    pub(super) fn example_names(&self, name: &str) -> bool {
        value_of(&self.example, name).is_some()
    }

    pub(super) fn refuse_another_value(&self, name: &str, expected: &str) -> Result<(), Failure> {
        self.values(name)
            .find(|(_, value)| *value != expected)
            .map_or(Ok(()), |(file, value)| Err(already_says(file, name, value)))
    }

    /// An empty line counts in `.env`, because `orbel start` does not fill it.
    pub(super) fn values(&self, name: &str) -> impl Iterator<Item = (&'static str, &str)> {
        let example = self.example_value(name).map(|value| (EXAMPLE, value));
        let local = value_of(&self.local, name).map(|value| (LOCAL, value));

        example.into_iter().chain(local)
    }

    fn example_value(&self, name: &str) -> Option<&str> {
        value_of(&self.example, name).filter(|value| !value.is_empty())
    }

    pub(super) fn add(&self, setting: &Setting) -> Result<String, Failure> {
        Folder::new(&self.project.root).write(EXAMPLE, &self.example_with([setting]))?;

        Ok(added(setting))
    }

    pub(super) fn example_with<'setting>(
        &self,
        settings: impl IntoIterator<Item = &'setting Setting>,
    ) -> String {
        settings
            .into_iter()
            .fold(self.example.clone(), |example, setting| {
                with_setting(&example, setting.name, &setting.value)
            })
    }

    pub(super) fn advice_without_address(
        &self,
        server: &str,
        service: Service,
    ) -> Result<String, Failure> {
        let name = service.setting_name();
        let value = value_of(&self.local, name)
            .or_else(|| value_of(&self.example, name))
            .unwrap_or_default();

        if !value.is_empty() || self.project.settings()?.value(name).is_some() {
            return Ok(String::new());
        }

        Ok(format!(
            "{name} is missing. To run {server} in Docker: orbel docker add {}\n",
            service.name()
        ))
    }
}

pub(super) fn added(Setting { name, value }: &Setting) -> String {
    format!("{name}={value} is in {EXAMPLE}. orbel start copies it to {LOCAL}.\n")
}

pub(super) fn already_says(file: &str, name: &str, value: &str) -> Failure {
    Failure::refused(format!(
        "{file} already says {name}={value}, so nothing was written. To change it, edit {EXAMPLE} \
         and {LOCAL}."
    ))
}
