const FUNCTIONS: [&str; 11] = [
    "array_rand",
    "lcg_value",
    "mt_rand",
    "mt_srand",
    "openssl_random_pseudo_bytes",
    "rand",
    "random_bytes",
    "random_int",
    "shuffle",
    "srand",
    "str_shuffle",
];

pub(crate) fn is_random_function(name: &str) -> bool {
    FUNCTIONS.contains(&name.to_ascii_lowercase().as_str())
}

/// `Random\RandomException` stays allowed: catching it draws nothing.
pub(crate) fn is_random_class(name: &str) -> bool {
    name.starts_with("Random\\Engine") || name == "Random\\Randomizer"
}
