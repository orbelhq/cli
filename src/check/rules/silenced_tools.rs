use crate::check::php_code::PhpCode;
use crate::check::violation::Violation;

/// What `PHPStan` and `PHP-CS-Fixer` obey in a comment. Longer words start with the same ones.
const ORDERS: [&str; 2] = ["@phpstan-ignore", "@php-cs-fixer-ignore"];

pub(crate) fn check(code: &PhpCode) -> impl Iterator<Item = (u32, Violation)> {
    code.comments.iter().flat_map(|comment| {
        (comment.line..)
            .zip(comment.text.lines())
            .filter_map(|(line, text)| {
                let order = ORDERS.into_iter().find(|order| text.contains(order))?;

                Some((line, silenced(order)))
            })
    })
}

fn silenced(order: &str) -> Violation {
    Violation::new(
        "X3",
        format!("{order} silences a tool"),
        "Remove this comment, then correct what the tool says",
    )
}
