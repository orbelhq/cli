const OPEN: &str = "<!-- orbel: this part belongs to Orbel, and orbel ai replaces it. Write yours outside of it. -->\n";
const CLOSE: &str = "\n<!-- /orbel -->";

/// What `AGENTS.md` contains. Only the part between the two marks belongs to Orbel.
pub(super) struct Agents<'text> {
    before: &'text str,
    pub(super) part: Option<&'text str>,
    after: &'text str,
}

impl<'text> Agents<'text> {
    pub(super) fn read(text: &'text str) -> Self {
        if let Some((before, rest)) = text.split_once(OPEN)
            && let Some((part, after)) = rest.split_once(CLOSE)
        {
            return Self {
                before,
                part: Some(part),
                after,
            };
        }

        // With one mark only, nobody can say where the part ends: it counts as changed, so it is never added twice.
        if text.contains(OPEN) || text.contains(CLOSE) {
            return Self {
                before: "",
                part: Some(text),
                after: "",
            };
        }

        Self {
            before: text,
            part: None,
            after: "\n",
        }
    }

    /// The same file with this part. A file without the marks receives it at its end.
    pub(super) fn with(&self, part: &str) -> String {
        let Self { before, after, .. } = self;

        if self.part.is_none() && !before.trim().is_empty() {
            return format!("{}\n\n{OPEN}{part}{CLOSE}{after}", before.trim_end());
        }

        format!("{before}{OPEN}{part}{CLOSE}{after}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replaces_only_the_part_between_the_marks() {
        let first = Agents::read("Our rules.\n").with("one");
        let first = format!("{first}Speak French.\n");
        let second = Agents::read(&first).with("two");

        assert_eq!(Agents::read(&first).part, Some("one"));
        assert_eq!(second, first.replace("\none\n", "\ntwo\n"));
        assert!(second.starts_with("Our rules.\n\n<!-- orbel"));
        assert!(second.ends_with("<!-- /orbel -->\nSpeak French.\n"));
    }

    #[test]
    fn starts_a_new_file_with_the_part() {
        assert_eq!(Agents::read("").with("one"), format!("{OPEN}one{CLOSE}\n"));
    }
}
