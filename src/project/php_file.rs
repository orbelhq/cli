mod declarations;
pub(crate) mod end_of_file;

use declarations::Declarations;
pub(crate) use declarations::DeclaredClass;

use crate::failure::Failure;
use crate::folder::Folder;

/// A PHP file of the project, where a command adds what is missing.
pub(crate) struct PhpFile {
    pub(crate) path: String,
    pub(crate) text: String,
    declarations: Declarations,
    error: Option<String>,
}

impl PhpFile {
    pub(crate) fn read(folder: &Folder<'_>, path: String) -> Result<Self, Failure> {
        let text = folder.read(&path)?.unwrap_or_default();

        Ok(Self::parse(path, text))
    }

    pub(crate) fn parse(path: String, text: String) -> Self {
        let file = php_rs_parser::parse(&text);

        Self {
            declarations: Declarations::of(&file.program),
            error: file.errors.first().map(ToString::to_string),
            path,
            text,
        }
    }

    pub(crate) fn refuse_an_error(&self) -> Result<(), Failure> {
        self.error.as_ref().map_or(Ok(()), |error| {
            Err(Failure::refused(format!(
                "Cannot read {}: {error}",
                self.path
            )))
        })
    }

    pub(crate) fn classes(&self) -> &[DeclaredClass] {
        &self.declarations.classes
    }

    /// PHP refuses a second class or import with the same short name, whatever its case.
    pub(crate) fn uses_the_name(&self, short_name: &str) -> bool {
        self.declarations
            .short_names()
            .any(|name| name.eq_ignore_ascii_case(short_name))
    }

    pub(crate) fn class(&self, name: &str) -> Option<&DeclaredClass> {
        self.classes().iter().find(|class| class.name == name)
    }

    /// `None` when the file has no `use` line to follow.
    pub(crate) fn with_import(&self, class: &str) -> Option<Self> {
        let imports = &self.declarations.imports;
        let next = imports.iter().find(|import| import.name.as_str() > class);
        let line = format!("use {class};");

        match next {
            Some(next) => self.with_text_at(next.start, &format!("{line}\n")),
            None => self.with_text_at(imports.last()?.end, &format!("\n{line}")),
        }
    }

    pub(crate) fn with_method(&self, class: &str, method: &str) -> Option<Self> {
        let (start, end) = self
            .text
            .split_at_checked(self.class(class)?.closing_brace)?;
        let start = start.trim_end();
        let space = if start.ends_with('{') { "\n" } else { "\n\n" };

        self.with_text(format!("{start}{space}{method}{end}"))
    }

    /// `None` when PHP would not run it.
    pub(crate) fn with_last_line(&self, line: &str) -> Option<Self> {
        let space = if self.text.ends_with('\n') { "" } else { "\n" };
        let text = format!("{}{space}{line}\n", self.text);

        end_of_file::is_reached(&text)
            .then(|| self.with_text(text))
            .flatten()
    }

    fn with_text_at(&self, place: usize, added: &str) -> Option<Self> {
        let (start, end) = self.text.split_at_checked(place)?;

        self.with_text(format!("{start}{added}{end}"))
    }

    fn with_text(&self, text: String) -> Option<Self> {
        let file = Self::parse(self.path.clone(), text);

        file.error.is_none().then_some(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(text: &str) -> PhpFile {
        PhpFile::parse("Invoice.php".to_owned(), text.to_owned())
    }

    #[test]
    fn adds_a_method_before_the_last_brace_of_the_class() {
        for (before, after) in [
            ("<?php\nclass A {}\n", "<?php\nclass A {\nM}\n"),
            (
                "<?php\nclass A\n{\n    // }\n}\nclass B {}\n",
                "<?php\nclass A\n{\n    // }\n\nM}\nclass B {}\n",
            ),
        ] {
            let method = "    public function pay(): void {}\n";
            let changed = file(before).with_method("A", method).unwrap();

            assert_eq!(changed.text, after.replace('M', method));
        }
    }

    #[test]
    fn adds_an_import_in_the_order_of_the_alphabet() {
        let text = "<?php\nuse App\\B;\nuse App\\D;\n";

        for (class, after) in [
            ("App\\A", "use App\\A;\nuse App\\B;\nuse App\\D;\n"),
            ("App\\C", "use App\\B;\nuse App\\C;\nuse App\\D;\n"),
            ("App\\E", "use App\\B;\nuse App\\D;\nuse App\\E;\n"),
        ] {
            let changed = file(text).with_import(class).unwrap();

            assert_eq!(changed.text, format!("<?php\n{after}"));
        }
        assert!(file("<?php\n").with_import("App\\A").is_none());
    }

    #[test]
    fn knows_the_names_that_the_file_already_uses() {
        let file = file("<?php\nuse App\\Send as Mail;\nuse App\\Pay;\nclass Bill {}\n");

        for name in ["mail", "Pay", "Bill"] {
            assert!(file.uses_the_name(name), "{name}");
        }
        assert!(!file.uses_the_name("Send"));
    }
}
