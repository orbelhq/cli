use std::path::Path;

use super::service::Service;
use crate::failure::Failure;
use crate::folder::Folder;

pub(crate) const COMPOSE_FILE: &str = "compose.yaml";
/// Docker reads these too, but only one of the four.
const OTHER_NAMES: [&str; 3] = ["compose.yml", "docker-compose.yaml", "docker-compose.yml"];
const FIRST_LINE: &str = "# Written by orbel docker, for your machine only.";
/// Ends the first line of each part that belongs to a service of Orbel.
const MARK: &str = "# orbel docker";
const SERVICES: &str = "services:";
const VOLUMES: &str = "volumes:";

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ComposeFile {
    pub(super) text: String,
}

impl ComposeFile {
    pub(super) fn new(project_name: &str) -> Self {
        Self {
            text: format!("{FIRST_LINE}\nname: {project_name}\n"),
        }
    }

    pub(crate) fn read(root: &Path) -> Result<Option<Self>, Failure> {
        Ok(Folder::new(root)
            .read(COMPOSE_FILE)?
            .map(|text| Self { text }))
    }

    /// Refuses a file that Orbel must not change.
    pub(super) fn read_if_changeable(root: &Path) -> Result<Option<Self>, Failure> {
        if Folder::new(root).may_lead_outside(COMPOSE_FILE) {
            return Err(Failure::refused(format!(
                "{COMPOSE_FILE} is a link, so it stays as it is."
            )));
        }

        let other = OTHER_NAMES.iter().find(|name| root.join(name).exists());

        if let Some(name) = other {
            return Err(refused_by_hand(name));
        }

        match Self::read(root)? {
            Some(file) if !file.is_written_by_orbel() => Err(refused_by_hand(COMPOSE_FILE)),
            file => Ok(file),
        }
    }

    pub(super) fn write(&self, root: &Path) -> Result<(), Failure> {
        Folder::new(root).write(COMPOSE_FILE, &self.text)
    }

    fn is_written_by_orbel(&self) -> bool {
        self.text.contains(FIRST_LINE) || !self.services().is_empty()
    }

    /// The services that Orbel wrote, never those that somebody added by hand.
    pub(crate) fn services(&self) -> Vec<Service> {
        let mut services: Vec<_> = self.text.lines().filter_map(marked_service).collect();
        services.sort_by_key(|service| service.name());
        services.dedup();

        services
    }

    pub(crate) fn port(&self, service: Service) -> Option<u16> {
        self.lines_of(service)
            .lines()
            .filter(|line| is_content(line))
            .find_map(|line| {
                line.split_once("127.0.0.1:")?
                    .1
                    .split_once(':')?
                    .0
                    .parse()
                    .ok()
            })
    }

    pub(super) fn add(&mut self, service: Service, port: u16) {
        let first_line = format!("  {}: {MARK}\n", service.name());
        let definition = format!("{first_line}{}", service.definition(port));

        self.text = insert(&self.text, SERVICES, &definition);

        if service.keeps_data() {
            self.text = insert(&self.text, VOLUMES, &first_line);
        }
    }

    pub(super) fn lines_of(&self, service: Service) -> String {
        self.separate(service).0
    }

    pub(super) fn remove(&mut self, service: Service) {
        let (_, others) = self.separate(service);

        self.text = [SERVICES, VOLUMES].iter().fold(others, |text, section| {
            without_empty_section(&text, section)
        });
    }

    /// The lines of the service, then all the others.
    fn separate(&self, service: Service) -> (String, String) {
        let mut lines = String::new();
        let mut others = String::new();
        let mut undecided = String::new();
        let mut is_inside = false;

        for line in self.text.split_inclusive('\n') {
            // The next line says if an empty line or a comment is inside the service.
            if !is_content(line) {
                undecided.push_str(line);
                continue;
            }

            let is_first_line = marked_service(line) == Some(service);
            let is_next_line = is_inside && line.starts_with("   ");
            let side = if is_next_line {
                &mut lines
            } else {
                &mut others
            };
            side.push_str(&undecided);
            undecided.clear();

            is_inside = is_first_line || is_next_line;
            let side = if is_inside { &mut lines } else { &mut others };
            side.push_str(line);
        }

        others.push_str(&undecided);

        (lines, others)
    }
}

fn refused_by_hand(name: &str) -> Failure {
    Failure::refused(format!(
        "{name} was written by hand, so it stays as it is. Add the service to it yourself, and \
         start it with: docker compose up"
    ))
}

fn is_content(line: &str) -> bool {
    let line = line.trim();

    !line.is_empty() && !line.starts_with('#')
}

fn marked_service(line: &str) -> Option<Service> {
    let name = line
        .trim_end()
        .strip_prefix("  ")?
        .strip_suffix(MARK)?
        .trim_end()
        .strip_suffix(':')?;

    Service::find(name)
}

fn is_header(line: &str, section: &str) -> bool {
    line.split('#')
        .next()
        .is_some_and(|key| key.trim_end() == section)
}

fn insert(text: &str, section: &str, lines: &str) -> String {
    let mut end = 0;

    for line in text.split_inclusive('\n') {
        end += line.len();

        if is_header(line, section) && line.ends_with('\n') {
            let (before, after) = text.split_at(end);
            return format!("{before}{lines}{after}");
        }
    }

    let gap = if text.ends_with('\n') { "" } else { "\n" };
    format!("{text}{gap}\n{section}\n{lines}")
}

/// Docker refuses a section that holds nothing. A comment beside its name stays.
fn without_empty_section(text: &str, section: &str) -> String {
    let lines: Vec<_> = text.split_inclusive('\n').collect();
    let mut parts = lines.splitn(2, |line| is_header(line, section));
    let (Some(before), Some(after)) = (parts.next(), parts.next()) else {
        return text.to_owned();
    };
    let next = after.iter().find(|line| is_content(line));

    if next.is_some_and(|line| line.starts_with(' ')) {
        return text.to_owned();
    }

    let header = lines.get(before.len()).copied().unwrap_or_default();

    if let Some((_, comment)) = header.split_once('#') {
        return format!("{}#{comment}{}", before.concat(), after.concat());
    }

    let before = before.strip_suffix(&["\n"]).unwrap_or(before);

    [before, after].concat().concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_with(services: &[Service]) -> ComposeFile {
        let mut file = ComposeFile::new("shop-000a");

        for service in services {
            file.add(*service, 20_000);
        }

        file
    }

    #[test]
    fn a_service_that_is_removed_leaves_the_file_as_it_was() {
        for others in [&[][..], &[Service::Redis]] {
            let before = file_with(others);
            let mut file = before.clone();

            file.add(Service::Postgresql, 20_001);
            assert_eq!(file.services().len(), others.len() + 1);
            file.remove(Service::Postgresql);

            assert_eq!(file.text, before.text);
        }
    }

    #[test]
    fn an_empty_line_or_a_comment_does_not_cut_a_service() {
        let mut file = file_with(&[Service::Redis]);
        let edited = file
            .text
            .replace("    ports:", "\n  # My note.\n    ports:");
        file.text = format!("{edited}  mine:\n");

        file.remove(Service::Redis);

        assert_eq!(
            file.text,
            "# Written by orbel docker, for your machine only.\nname: shop-000a\n\nvolumes:\n  \
             mine:\n"
        );
    }

    #[test]
    fn a_comment_above_the_next_service_stays() {
        let mut file = file_with(&[Service::Redis]);
        file.text = file.text.replace(
            "\nvolumes:",
            "  # Mine.\n  mine:\n    image: mine\n\nvolumes:",
        );

        file.remove(Service::Redis);

        assert!(
            file.text
                .ends_with("services:\n  # Mine.\n  mine:\n    image: mine\n")
        );
    }

    #[test]
    fn a_comment_above_a_removed_service_or_beside_its_section_stays() {
        let mut file = file_with(&[Service::Redis]);
        file.text = file
            .text
            .replace("services:\n", "services: # Ask Ann.\n  # My note.\n\n");

        file.remove(Service::Redis);

        assert!(file.text.ends_with("\n# Ask Ann.\n  # My note.\n\n"));
    }

    #[test]
    fn a_port_in_a_comment_is_not_the_port() {
        let mut file = file_with(&[Service::Redis]);
        file.text = file
            .text
            .replace("    ports:", "    # 127.0.0.1:1:6379\n    ports:");

        assert_eq!(file.port(Service::Redis), Some(20_000));
    }

    #[test]
    fn a_service_written_by_hand_is_never_one_of_orbel() {
        let mut file = file_with(&[]);
        file.text = insert(&file.text, "services:", "  redis:\n    image: mine\n");
        let before = file.text.clone();

        assert_eq!(file.services(), []);
        file.remove(Service::Redis);
        assert_eq!(file.text, before);
    }

    #[test]
    fn the_order_of_the_sections_and_their_comments_do_not_matter() {
        let mut file = ComposeFile {
            text: "volumes: # Mine.\r\n  mine:\r\nservices:\r\n  mine:\r\n    image: a".to_owned(),
        };

        file.add(Service::Redis, 20_000);

        assert_eq!(file.services(), [Service::Redis]);
        assert_eq!(file.port(Service::Redis), Some(20_000));
        assert_eq!(file.text.matches("volumes:\n").count(), 0);
    }
}
