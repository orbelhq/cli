use crate::failure::Failure;
use crate::terminal;

/// The countries that receive the SMS, each in two capital letters (ISO 3166).
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Countries(Vec<String>);

impl Countries {
    pub(super) fn ask() -> Result<Self, Failure> {
        let question = "Which countries receive your SMS? Write their two letters, like CI,FR: ";
        let answer = terminal::ask(question)?.ok_or_else(|| {
            Failure::WrongUsage(
                "Say which countries receive your SMS, like: orbel add auth --with sms-otp \
                 --countries CI,FR"
                    .to_owned(),
            )
        })?;

        Self::parse(&answer)
    }

    pub(super) fn parse(codes: &str) -> Result<Self, Failure> {
        codes
            .split(',')
            .map(|code| {
                let is_accepted =
                    code.len() == 2 && code.bytes().all(|letter| letter.is_ascii_uppercase());

                is_accepted.then(|| code.to_owned()).ok_or_else(|| {
                    Failure::WrongUsage(format!(
                        "\"{code}\" is not the code of a country. Write its two capital letters, \
                         like CI or FR."
                    ))
                })
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// As PHP receives them: `'CI', 'FR'`.
    pub(super) fn arguments(&self) -> String {
        let Self(codes) = self;

        format!("'{}'", codes.join("', '"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_each_country_as_php_receives_it() {
        assert_eq!(Countries::parse("CI").unwrap().arguments(), "'CI'");
        assert_eq!(Countries::parse("CI,FR").unwrap().arguments(), "'CI', 'FR'");
    }

    #[test]
    fn refuses_what_is_not_two_capital_letters() {
        for codes in ["", "ci", "CIV", "CI,", "CI, FR", "C1", "\u{c9}", "ivory"] {
            assert!(Countries::parse(codes).is_err(), "{codes}");
        }
    }
}
