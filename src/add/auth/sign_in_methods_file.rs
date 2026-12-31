use super::end_of_file;
use super::requested_methods::RequestedMethods;
use super::sign_in_method::SignInMethod;
use crate::check::parser;
use crate::check::php_code::{PhpCode, ReferenceKind};
use crate::failure::Failure;
use crate::folder::Folder;
use crate::project::Project;

/// Each project that signs its users in has this file, and only one domain has it.
pub(super) const FILE: &str = "EntryPoints/SignInMethods.php";

const COMPLETE_NAME: &str = "\\Orbel\\SignIn\\SignInMethod";

/// `SignInMethods.php`, with one line for each way to sign in beside the password.
pub(super) struct SignInMethodsFile {
    pub(super) path: String,
    pub(super) text: String,
    code: PhpCode,
    answers: Vec<String>,
}

impl SignInMethodsFile {
    pub(super) fn read(project: &Project, domain: &str) -> Result<Self, Failure> {
        let path = format!("src/{domain}/{FILE}");
        let folder = Folder::new(&project.root);

        if folder.may_lead_outside(&path) {
            return Err(Failure::refused(format!(
                "{path} is a link, so it stays as it is."
            )));
        }

        let text = folder.read(&path)?.unwrap_or_default();

        Self::parse(path, text)
    }

    pub(super) fn parse(path: String, text: String) -> Result<Self, Failure> {
        let code = parser::parse(&text);

        if let Some(error) = code.syntax_errors.first() {
            return Err(Failure::refused(format!(
                "Cannot read {path}: {}",
                error.message
            )));
        }

        Ok(Self {
            path,
            text,
            code,
            answers: Vec::new(),
        })
    }

    pub(super) fn with(mut self, requested: &RequestedMethods) -> Result<Self, Failure> {
        let missing = requested
            .methods
            .iter()
            .filter(|method| !self.has(**method));
        let lines: Vec<_> = missing
            .map(|method| line(COMPLETE_NAME, *method, requested))
            .collect();
        let refusal = format!(
            "orbel cannot add a line at the end of {}, so nothing was written. \
             Add this yourself, then try again: {}",
            self.path,
            lines.join(" ")
        );

        for method in &requested.methods {
            if self.has(*method) {
                self.answers.push(format!(
                    "{} already has SignInMethod::{}(), so this line stays as it is.\n",
                    self.path,
                    method.php_name()
                ));
            } else {
                self = self
                    .with_line(*method, requested)
                    .ok_or_else(|| Failure::refused(&refusal))?;
            }
        }

        Ok(self)
    }

    pub(super) fn answer(&self) -> String {
        self.answers.concat()
    }

    pub(super) fn has(&self, method: SignInMethod) -> bool {
        has_method(&self.code, method.php_name())
    }

    /// `None` when PHP would not run it.
    fn with_line(self, method: SignInMethod, requested: &RequestedMethods) -> Option<Self> {
        // A tool can take away an import that no line uses yet.
        ["SignInMethod", COMPLETE_NAME]
            .into_iter()
            .find_map(|class| {
                let line = line(class, method, requested);
                let text = self.text_with(&line);
                let code = parser::parse(&text);
                let answer = format!("{} has a new line: {line}\n", self.path);

                (has_method(&code, method.php_name()) && end_of_file::is_reached(&text)).then(
                    || Self {
                        path: self.path.clone(),
                        answers: [self.answers.as_slice(), &[answer]].concat(),
                        text,
                        code,
                    },
                )
            })
    }

    fn text_with(&self, line: &str) -> String {
        let is_first = !self.code.references.iter().any(|reference| {
            matches!(&reference.kind,
                ReferenceKind::ClassMember { class, .. } if is_the_package(class))
        });
        let space = if is_first { "\n" } else { "" };
        let end = if self.text.ends_with('\n') { "" } else { "\n" };

        format!("{}{end}{space}{line}\n", self.text)
    }
}

fn line(class: &str, method: SignInMethod, requested: &RequestedMethods) -> String {
    let arguments = requested.arguments(method);

    format!("{class}::{}({arguments});", method.php_name())
}

/// PHP ignores the case of a class and of a method.
fn is_the_package(class: &str) -> bool {
    COMPLETE_NAME
        .strip_prefix('\\')
        .is_some_and(|name| class.eq_ignore_ascii_case(name))
}

fn has_method(code: &PhpCode, name: &str) -> bool {
    code.references.iter().any(|reference| {
        matches!(
            &reference.kind,
            ReferenceKind::ClassMember { class, member }
                if is_the_package(class) && member.eq_ignore_ascii_case(name)
        )
    })
}
