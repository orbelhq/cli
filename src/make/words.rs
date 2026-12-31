/// A name such as `OrderItem`, as each place writes it.
pub(super) struct Words(Vec<String>);

impl Words {
    pub(super) fn parse(name: &str) -> Option<Self> {
        let is_accepted = name.starts_with(|first: char| first.is_ascii_uppercase())
            && name.bytes().all(|letter| letter.is_ascii_alphanumeric());

        is_accepted.then(|| Self(split(name)))
    }

    /// The rules of English that need no dictionary: `Person` becomes `Persons`.
    pub(super) fn plural(&self) -> Self {
        let mut words = self.0.clone();

        if let Some(last) = words.last_mut() {
            *last = plural_of(last);
        }

        Self(words)
    }

    /// `Address`, `Status` and `Analysis` end like a plural, and are not.
    pub(super) fn look_plural(&self) -> bool {
        self.0.last().is_some_and(|last| {
            ends_with(last, &["s"]) && !["ss", "us", "is"].iter().any(|end| last.ends_with(end))
        })
    }

    /// `CancelInvoice` has `Cancel` before `Invoice`.
    pub(super) fn before(&self, end: &Self) -> Option<Self> {
        self.0
            .strip_suffix(end.0.as_slice())
            .map(|start| Self(start.to_vec()))
    }

    /// `InvoiceCancelled` has `Cancelled` after `Invoice`.
    pub(super) fn after(&self, start: &Self) -> Option<Self> {
        self.0
            .strip_prefix(start.0.as_slice())
            .map(|end| Self(end.to_vec()))
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &String> {
        self.0.iter()
    }

    pub(super) fn pascal_case(&self) -> String {
        self.0.concat()
    }

    pub(super) fn camel_case(&self) -> String {
        let (first, others) = self.0.split_at(1);

        first.concat().to_ascii_lowercase() + &others.concat()
    }

    pub(super) fn snake_case(&self) -> String {
        self.0.join("_").to_ascii_lowercase()
    }

    pub(super) fn kebab_case(&self) -> String {
        self.0.join("-").to_ascii_lowercase()
    }
}

/// The name of the variable that holds one object of a class.
pub(super) fn variable(class: &str) -> String {
    Words::parse(class).map_or_else(|| class.to_owned(), |words| words.camel_case())
}

pub(super) fn plural(class: &str) -> String {
    Words::parse(class).map_or_else(|| class.to_owned(), |words| words.plural().pascal_case())
}

/// The word for several objects of a class, in an address.
pub(super) fn address(class: &str) -> String {
    Words::parse(class).map_or_else(|| class.to_owned(), |words| words.plural().kebab_case())
}

/// The name of the variable that holds several objects of a class.
pub(super) fn plural_variable(class: &str) -> String {
    Words::parse(class).map_or_else(|| class.to_owned(), |words| words.plural().camel_case())
}

pub(super) fn capitalized(word: &str) -> String {
    let (first, others) = word.split_at_checked(1).unwrap_or((word, ""));

    first.to_ascii_uppercase() + others
}

/// `APIKey` has two words, and `APIs` has one: the last capital letter begins the next word, unless
/// only the `s` of a plural follows it.
fn split(name: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    let mut before = None;

    for (place, letter) in name.char_indices() {
        let rest = name.get(place + 1..).unwrap_or_default();
        let begins_small_letters =
            rest != "s" && rest.starts_with(|next: char| next.is_ascii_lowercase());
        let follows_a_capital = before.is_some_and(|before: char| before.is_ascii_uppercase());
        let begins_a_word =
            letter.is_ascii_uppercase() && (begins_small_letters || !follows_a_capital);

        match words.last_mut() {
            Some(word) if !begins_a_word => word.push(letter),
            _ => words.push(letter.to_string()),
        }
        before = Some(letter);
    }

    words
}

fn plural_of(word: &str) -> String {
    match word.strip_suffix('y') {
        Some(start) if !ends_with(word, &["ay", "ey", "oy", "uy"]) => format!("{start}ies"),
        _ if ends_with(word, &["s", "x", "z", "ch", "sh"]) => format!("{word}es"),
        _ => format!("{word}s"),
    }
}

fn ends_with(word: &str, ends: &[&str]) -> bool {
    let word = word.to_ascii_lowercase();

    ends.iter().any(|end| word.ends_with(end))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(name: &str) -> Words {
        Words::parse(name).unwrap()
    }

    #[test]
    fn writes_a_name_for_each_place() {
        for (name, camel, snake, kebab) in [
            ("Invoice", "invoice", "invoice", "invoice"),
            ("OrderItem", "orderItem", "order_item", "order-item"),
            ("APIKey", "apiKey", "api_key", "api-key"),
            ("Form2Page", "form2Page", "form2_page", "form2-page"),
            ("PDF", "pdf", "pdf", "pdf"),
            ("OpenAPIs", "openAPIs", "open_apis", "open-apis"),
        ] {
            let words = words(name);

            assert_eq!(words.pascal_case(), name);
            assert_eq!(words.camel_case(), camel);
            assert_eq!(words.snake_case(), snake);
            assert_eq!(words.kebab_case(), kebab);
        }
    }

    #[test]
    fn gives_the_plural_of_the_last_word() {
        for (one, several) in [
            ("Invoice", "Invoices"),
            ("Company", "Companies"),
            ("Survey", "Surveys"),
            ("Address", "Addresses"),
            ("TaxBox", "TaxBoxes"),
            ("Branch", "Branches"),
            ("OrderStatus", "OrderStatuses"),
            ("API", "APIs"),
        ] {
            assert_eq!(words(one).plural().pascal_case(), several);
        }
    }

    #[test]
    fn knows_a_name_that_looks_plural() {
        for several in ["OrderItems", "APIs", "SMS"] {
            assert!(words(several).look_plural(), "{several}");
        }

        for one in ["OrderItem", "Address", "OrderStatus", "Analysis"] {
            assert!(!words(one).look_plural(), "{one}");
        }
    }

    #[test]
    fn refuses_what_a_class_or_a_folder_cannot_hold() {
        for name in [
            "",
            "invoice",
            "My-Invoice",
            "2Invoices",
            "../Invoice",
            "Fac\u{e7}ade",
        ] {
            assert!(Words::parse(name).is_none(), "{name}");
        }
    }
}
