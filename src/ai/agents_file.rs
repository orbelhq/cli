const START_MARKER: &str = "<!-- orbel: this part belongs to Orbel, and orbel ai sync replaces it. \
    Write yours outside of it. -->\n";
const END_MARKER: &str = "\n<!-- /orbel -->";

/// Only the section between the two markers belongs to Orbel.
pub(super) struct AgentsFile<'text> {
    before: &'text str,
    pub(super) section: Option<&'text str>,
    after: &'text str,
}

impl<'text> AgentsFile<'text> {
    pub(super) fn read(text: &'text str) -> Self {
        if let Some((before, rest)) = text.split_once(START_MARKER)
            && let Some((section, after)) = rest.split_once(END_MARKER)
        {
            return Self {
                before,
                section: Some(section),
                after,
            };
        }

        // With one marker only, the end of the section is unknown: it counts as changed.
        if text.contains(START_MARKER) || text.contains(END_MARKER) {
            return Self {
                before: "",
                section: Some(text),
                after: "",
            };
        }

        Self {
            before: text,
            section: None,
            after: "\n",
        }
    }

    pub(super) fn with_section(&self, section: &str) -> String {
        let Self { before, after, .. } = self;

        if self.section.is_none() && !before.trim().is_empty() {
            return format!(
                "{}\n\n{START_MARKER}{section}{END_MARKER}{after}",
                before.trim_end()
            );
        }

        format!("{before}{START_MARKER}{section}{END_MARKER}{after}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_only_the_section_between_the_markers() {
        let first = AgentsFile::read("Our rules.\n").with_section("one");
        let first = format!("{first}Speak French.\n");
        let second = AgentsFile::read(&first).with_section("two");

        assert_eq!(AgentsFile::read(&first).section, Some("one"));
        assert_eq!(second, first.replace("\none\n", "\ntwo\n"));
        assert!(second.starts_with("Our rules.\n\n<!-- orbel"));
        assert!(second.ends_with("<!-- /orbel -->\nSpeak French.\n"));
    }

    #[test]
    fn starts_a_new_file_with_the_section() {
        assert_eq!(
            AgentsFile::read("").with_section("one"),
            format!("{START_MARKER}one{END_MARKER}\n")
        );
    }
}
