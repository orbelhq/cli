/// `standard, express or slow`.
pub(super) fn join(words: &[String], conjunction: &str) -> String {
    match words {
        [first @ .., before_last, last] => {
            let before = [first, std::slice::from_ref(before_last)]
                .concat()
                .join(", ");

            format!("{before} {conjunction} {last}")
        }
        _ => words.concat(),
    }
}

/// `pair of phone and IP address`: their values are counted together.
pub(super) fn group_of(names: &[String]) -> String {
    let kind = match names.len() {
        0 | 1 => "",
        2 => "pair of ",
        _ => "set of ",
    };

    format!("{kind}{}", join(names, "and"))
}
