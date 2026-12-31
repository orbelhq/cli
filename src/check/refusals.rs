use std::path::Path;

use crate::check::class_index::ClassIndex;
use crate::check::parse_each;
use crate::check::php_code::{Class, short_name};
use crate::check::source_file::SourceFile;
use crate::check::source_tree::SourceTree;
use crate::check::tables::unique_keys::UniqueKeys;
use crate::failure::Failure;

/// What a domain refuses.
pub(crate) struct Refusal {
    pub(crate) domain: String,
    /// What the caller of the API receives.
    pub(crate) code: String,
    pub(crate) sentence: Option<String>,
    /// Those of the unique key that has this code.
    pub(crate) unique_columns: Vec<String>,
}

pub(crate) fn read(root: &Path) -> Result<Vec<Refusal>, Failure> {
    let mut files = SourceTree::read(root)?.files;
    files.retain(SourceFile::is_among_the_errors);
    // Each disk gives the files in its own order.
    files.sort_by(|one, other| one.path.cmp(&other.path));
    let files = parse_each(root, files)?;
    let classes = ClassIndex::new(files.iter().map(|(_, code)| code));
    let keys = UniqueKeys::read(root)?;

    Ok(files
        .iter()
        .flat_map(|(file, code)| code.classes.iter().map(move |class| (file, class)))
        .filter(|(_, class)| !class.definition.is_abstract && classes.is_refusal(&class.name))
        .map(|(file, class)| refusal(file, class, &keys))
        .collect())
}

fn refusal(file: &SourceFile, class: &Class, keys: &UniqueKeys) -> Refusal {
    let code = code_of(short_name(&class.name));

    Refusal {
        domain: file.domain.clone(),
        sentence: class.definition.message.clone(),
        unique_columns: keys.columns_of(&code).to_vec(),
        code,
    }
}

/// `OrderAlreadyShipped` gives `order_already_shipped`, and `PINCode` gives `pin_code`.
fn code_of(class: &str) -> String {
    let letters: Vec<char> = class.chars().collect();
    let mut code = String::new();

    for (position, letter) in letters.iter().enumerate() {
        let before = position
            .checked_sub(1)
            .and_then(|before| letters.get(before));

        if before.is_some_and(|before| starts_a_word(*before, *letter, letters.get(position + 1))) {
            code.push('_');
        }

        code.push(letter.to_ascii_lowercase());
    }

    code
}

fn starts_a_word(before: char, letter: char, after: Option<&char>) -> bool {
    let ends_a_word = before.is_ascii_lowercase() || before.is_ascii_digit();
    let ends_an_acronym =
        before.is_ascii_uppercase() && after.is_some_and(char::is_ascii_lowercase);

    letter.is_ascii_uppercase() && (ends_a_word || ends_an_acronym)
}

#[cfg(test)]
mod tests {
    use super::code_of;

    #[test]
    fn gives_the_code_of_the_core() {
        for (class, code) in [
            ("OrderAlreadyShipped", "order_already_shipped"),
            ("PINCode", "pin_code"),
            ("WrongPIN", "wrong_pin"),
            ("Room12Closed", "room12_closed"),
        ] {
            assert_eq!(code_of(class), code);
        }
    }
}
