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

pub(super) fn is_a_word_of_php(name: &str) -> bool {
    is_in(WORDS_OF_PHP, name)
}

/// PHP does not see the difference between `DataBase` and `Database`.
pub(super) fn is_a_class_of_the_files(name: &str) -> bool {
    CLASSES_OF_THE_FILES
        .iter()
        .any(|class| class.eq_ignore_ascii_case(name))
}

pub(super) fn is_a_word_of_sql(table: &str) -> bool {
    table.starts_with("sqlite_") || is_in(WORDS_OF_SQL, table)
}

pub(super) fn is_an_empty_word(word: &str) -> bool {
    EMPTY_WORDS
        .iter()
        .any(|empty| empty.eq_ignore_ascii_case(word))
}

fn is_in(words: &str, name: &str) -> bool {
    words
        .split_whitespace()
        .any(|word| word.eq_ignore_ascii_case(name))
}
