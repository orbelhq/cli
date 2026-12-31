use std::collections::BTreeMap;

use super::changes::Changes;
use super::domain_files::DomainFiles;
use super::forbidden_names::refuse_an_empty_word;
use super::taken_names;
use super::words::{self, Words};
use crate::failure::Failure;
use crate::project::Project;

/// What a person types about a new rule.
#[derive(Clone, Copy)]
pub(super) struct Rule<'words> {
    pub(super) sentence: &'words str,
    pub(super) code: &'words str,
}

/// Everything that the new files name.
struct NewRefusal<'domain> {
    rule: Rule<'domain>,
    /// `InvoiceAlreadyPaid`, for the code `invoice_already_paid`.
    class: String,
    domain: &'domain str,
}

pub(super) fn make(
    project: &Project,
    rule: Rule<'_>,
    files: &DomainFiles,
) -> Result<String, Failure> {
    refuse_the_sentence(rule.sentence)?;
    let class = class_of(rule.code)?;
    refuse_an_empty_word(&class, "what is refused")?;
    taken_names::refuse_a_class(project, &class)?;

    let refusal = NewRefusal {
        rule,
        class,
        domain: &files.name,
    };
    refusal.changes().write(project)?;

    Ok(refusal.answer())
}

fn refuse_the_sentence(sentence: &str) -> Result<(), Failure> {
    if sentence.trim().is_empty() || sentence.contains(char::is_control) {
        return Err(Failure::WrongUsage(
            "Write the rule in one sentence, on one line, like \"A paid invoice cannot be \
             cancelled.\""
                .to_owned(),
        ));
    }

    Ok(())
}

/// The core reads the code in the name of the class, so the name must give the same code again.
fn class_of(code: &str) -> Result<String, Failure> {
    let class: Vec<_> = code.split('_').map(words::capitalized).collect();
    let class = class.concat();
    let words =
        Words::parse(&class).filter(|words| words.iter().count() > 1 && words.snake_case() == code);

    words.map(|_| class).ok_or_else(|| {
        Failure::WrongUsage(format!(
            "\"{code}\" cannot be the code of a rule. Write at least two words in small letters, \
             like invoice_already_paid."
        ))
    })
}

impl NewRefusal<'_> {
    fn changes(&self) -> Changes {
        let refusal = self.fill(include_str!("rule/refusal.php.stub"));
        let test = self.fill(include_str!("rule/test.php.stub"));

        Changes {
            new: BTreeMap::from([(self.file(), refusal), (self.test(), test)]),
            changed: Vec::new(),
        }
    }

    /// The sentence comes last, because it can contain anything.
    fn fill(&self, text: &str) -> String {
        let sentence = self
            .rule
            .sentence
            .replace('\\', "\\\\")
            .replace('\'', "\\'");

        text.replace("{Domain}", self.domain)
            .replace("{Refusal}", &self.class)
            .replace("{sentence}", &sentence)
    }

    fn file(&self) -> String {
        format!("src/{}/Domain/Errors/{}.php", self.domain, self.class)
    }

    fn test(&self) -> String {
        format!("tests/{}/Domain/{}Test.php", self.domain, self.class)
    }

    fn answer(&self) -> String {
        let class = &self.class;

        format!(
            "{} is written. The client receives the status 409, with your sentence and the code \
             {}.\n\
             If the value sent is wrong by itself, extend Invalid, not Conflict: the status is \
             then 422.\n\
             In the class of src/{}/Domain that refuses, add: use \
             App\\{}\\Domain\\Errors\\{class};\n\
             Then begin its method with: {class}::when(<what is refused>);\n\
             {} has two tests for you to write.\n",
            self.file(),
            self.rule.code,
            self.domain,
            self.domain,
            self.test()
        )
    }
}
