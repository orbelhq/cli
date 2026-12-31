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
            last.ends_with('s') && !["ss", "us", "is"].iter().any(|end| last.ends_with(end))
        })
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

/// `APIKey` has two words: the last capital letter of a group begins the next word.
fn split(name: &str) -> Vec<String> {
    let letters: Vec<char> = name.chars().collect();
    let mut words: Vec<String> = Vec::new();

    for (place, letter) in letters.iter().enumerate() {
        let follows_a_small_letter = place
            .checked_sub(1)
            .and_then(|before| letters.get(before))
            .is_none_or(|before| !before.is_ascii_uppercase());
        let begins_small_letters = letters.get(place + 1).is_some_and(char::is_ascii_lowercase);
        let begins_a_word =
            letter.is_ascii_uppercase() && (follows_a_small_letter || begins_small_letters);

        match words.last_mut() {
            Some(word) if !begins_a_word => word.push(*letter),
            _ => words.push(letter.to_string()),
        }
    }

    words
}

fn plural_of(word: &str) -> String {
    let ends_with = |ends: &[&str]| ends.iter().any(|end| word.ends_with(end));

    match word.strip_suffix('y') {
        Some(start) if !start.is_empty() && !ends_with(&["ay", "ey", "oy", "uy"]) => {
            format!("{start}ies")
        }
        _ if ends_with(&["s", "x", "z", "ch", "sh"]) => format!("{word}es"),
        _ => format!("{word}s"),
    }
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
        ] {
            assert_eq!(words(one).plural().pascal_case(), several);
        }
    }

    #[test]
    fn knows_a_name_that_looks_plural() {
        assert!(words("OrderItems").look_plural());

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
