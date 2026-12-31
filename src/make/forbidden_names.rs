/// <https://www.php.net/manual/en/reserved.keywords.php> and
/// <https://www.php.net/manual/en/reserved.other-reserved-words.php>
const WORDS_OF_PHP: [&str; 84] = [
    "abstract",
    "and",
    "array",
    "as",
    "bool",
    "break",
    "callable",
    "case",
    "catch",
    "class",
    "clone",
    "const",
    "continue",
    "declare",
    "default",
    "die",
    "do",
    "echo",
    "else",
    "elseif",
    "empty",
    "enddeclare",
    "endfor",
    "endforeach",
    "endif",
    "endswitch",
    "endwhile",
    "eval",
    "exit",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "fn",
    "for",
    "foreach",
    "function",
    "global",
    "goto",
    "if",
    "implements",
    "include",
    "instanceof",
    "insteadof",
    "int",
    "interface",
    "isset",
    "iterable",
    "list",
    "match",
    "mixed",
    "namespace",
    "never",
    "new",
    "null",
    "object",
    "or",
    "parent",
    "print",
    "private",
    "protected",
    "public",
    "readonly",
    "require",
    "return",
    "self",
    "static",
    "string",
    "switch",
    "this",
    "throw",
    "trait",
    "true",
    "try",
    "unset",
    "use",
    "var",
    "void",
    "while",
    "xor",
    "yield",
    "enum",
    "resource",
];

/// The new files already use these classes under their short name.
const CLASSES_OF_THE_FILES: [&str; 4] = ["Caller", "Database", "Override", "Owner"];

/// <https://dev.mysql.com/doc/mysqld-version-reference/en/keywords-8-4.html>
const PLURALS_OF_MYSQL: [&str; 9] = [
    "databases",
    "groups",
    "keys",
    "lines",
    "reads",
    "references",
    "rows",
    "schemas",
    "values",
];

pub(super) fn is_a_word_of_php(name: &str) -> bool {
    WORDS_OF_PHP.contains(&name.to_ascii_lowercase().as_str())
}

pub(super) fn is_a_class_of_the_files(name: &str) -> bool {
    CLASSES_OF_THE_FILES.contains(&name)
}

pub(super) fn is_a_word_of_mysql(table: &str) -> bool {
    PLURALS_OF_MYSQL.contains(&table)
}
