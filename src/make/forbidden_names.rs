use super::words::{self, Words};
use crate::failure::Failure;

/// <https://www.php.net/manual/en/reserved.keywords.php> and
/// <https://www.php.net/manual/en/reserved.other-reserved-words.php>
const WORDS_OF_PHP: &str = include_str!("php_words.txt");

/// What `SQLite` 3.55, `MySQL` 8.4 or `PostgreSQL` 18 refuses as the name of a table.
const WORDS_OF_SQL: &str = include_str!("sql_words.txt");

/// The new files already use these classes under their short name.
const CLASSES_OF_THE_FILES: [&str; 6] = [
    "AggregateRoot",
    "Caller",
    "Database",
    "Override",
    "Owner",
    "OwnerId",
];

const EMPTY_WORDS: [&str; 8] = [
    "Manager", "Helper", "Util", "Common", "Misc", "Data", "Impl", "Base",
];

/// H1 refuses these words in an address, and H2 keeps `search` for a search.
const WORDS_THAT_NO_ADDRESS_SAYS: [&str; 7] = [
    "create", "read", "get", "list", "update", "delete", "search",
];

/// Why PHP refuses a class with this name.
pub(super) fn fault_of_a_class(name: &str) -> Option<String> {
    if is_in(WORDS_OF_PHP, name) {
        return Some(format!(
            "PHP keeps the word {name} for itself, so no class can have this name."
        ));
    }

    is_a_class_of_the_files(name)
        .then(|| format!("The files of a domain already use another class named {name}."))
}

/// PHP does not see the difference between `DataBase` and `Database`.
fn is_a_class_of_the_files(name: &str) -> bool {
    CLASSES_OF_THE_FILES
        .iter()
        .any(|class| class.eq_ignore_ascii_case(name))
}

pub(super) fn is_a_word_of_sql(table: &str) -> bool {
    table.starts_with("sqlite_") || is_in(WORDS_OF_SQL, table)
}

/// `what` is what the name says, such as "what happens".
pub(super) fn refuse_a_wrong_class(name: &str, what: &str) -> Result<(), Failure> {
    refuse_an_empty_word(name, what)?;

    fault_of_a_class(name).map_or(Ok(()), |reason| {
        Err(Failure::WrongUsage(format!("{reason} Give another name.")))
    })
}

/// `what` is what a name says, such as "what happens".
pub(super) fn refuse_an_empty_word(name: &str, what: &str) -> Result<(), Failure> {
    let words = Words::parse(&words::capitalized(name));
    let empty = words
        .iter()
        .flat_map(Words::iter)
        .find(|word| is_an_empty_word(word));

    empty.map_or(Ok(()), |word| {
        Err(Failure::WrongUsage(format!(
            "The word {word} does not say {what}. Give another name."
        )))
    })
}

pub(super) fn is_an_empty_word(word: &str) -> bool {
    EMPTY_WORDS
        .iter()
        .any(|empty| empty.eq_ignore_ascii_case(word))
}

pub(super) fn is_refused_in_an_address(word: &str) -> bool {
    WORDS_THAT_NO_ADDRESS_SAYS.contains(&word)
}

fn is_in(words: &str, name: &str) -> bool {
    words
        .split_whitespace()
        .any(|word| word.eq_ignore_ascii_case(name))
}
