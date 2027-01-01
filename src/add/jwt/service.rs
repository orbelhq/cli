use std::net::Ipv4Addr;

use crate::failure::Failure;
use crate::terminal;

/// The address that the service writes in each of its tokens.
pub(super) struct Issuer(String);

impl Issuer {
    pub(super) fn ask() -> Result<Self, Failure> {
        let question = "Which address does the service call its issuer? Write it like \
                        https://login.example.com/staff: ";

        Self::parse(&answer_to(question)?)
    }

    /// `http` only works on the machine of a person, and this address is for every machine.
    pub(super) fn parse(address: &str) -> Result<Self, Failure> {
        let is_accepted = address.strip_prefix("https://").is_some_and(|rest| {
            let (server, path) = rest.split_once('/').unwrap_or((rest, ""));

            is_a_server(server) && !path.contains(is_not_in_a_path)
        });

        is_accepted
            .then(|| Self(address.to_owned()))
            .ok_or_else(|| {
                Failure::WrongUsage(format!(
                    "\"{address}\" is not the address of a service. Write the one that it calls \
                     its issuer, like https://login.example.com/staff."
                ))
            })
    }

    pub(super) fn as_str(&self) -> &str {
        &self.0
    }
}

/// The name of this API in the service.
pub(super) struct Audience(String);

impl Audience {
    pub(super) fn ask() -> Result<Self, Failure> {
        Self::parse(&answer_to(
            "Which name does your API have there? The service calls it the audience: ",
        )?)
    }

    pub(super) fn parse(name: &str) -> Result<Self, Failure> {
        if name.is_empty() || name.trim() != name || name.contains(char::is_control) {
            return Err(Failure::WrongUsage(format!(
                "\"{}\" is not the name of an API. Write the one that yours has in the service, \
                 like shop.",
                name.escape_debug()
            )));
        }

        Ok(Self(name.to_owned()))
    }

    /// As PHP reads it between simple quotes.
    pub(super) fn to_php(&self) -> String {
        format!("'{}'", self.0.replace('\\', "\\\\").replace('\'', "\\'"))
    }
}

fn is_a_server(text: &str) -> bool {
    let (host, port) = text.split_once(':').unwrap_or((text, "443"));
    let is_a_port = !port.starts_with('+') && port.parse::<u16>().is_ok();

    is_a_port && is_a_host(host)
}

fn is_a_host(text: &str) -> bool {
    let last_part = text.rsplit('.').next().unwrap_or(text);

    if last_part.parse::<u64>().is_ok() {
        return text.parse::<Ipv4Addr>().is_ok();
    }

    text.contains(char::is_alphanumeric)
        && text
            .chars()
            .all(|letter| letter.is_alphanumeric() || ".-_".contains(letter))
}

fn is_not_in_a_path(letter: char) -> bool {
    letter.is_whitespace() || letter.is_control() || "?#".contains(letter)
}

fn answer_to(question: &str) -> Result<String, Failure> {
    terminal::ask(question)?.ok_or_else(|| {
        Failure::WrongUsage(
            "Say which service, and the name of your API there, like: orbel add jwt --issuer \
             https://login.example.com/staff --audience shop"
                .to_owned(),
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_the_addresses_of_the_known_services() {
        for address in [
            "https://login.microsoftonline.com/11111111-2222-3333-4444-555555555555/v2.0",
            "https://shop.eu.auth0.com/",
            "https://keycloak.example.com:8443/realms/staff",
            "https://login.example.com/@staff",
            "https://my_keycloak:8443/realms/staff",
            "https://10.0.0.7/realms/staff",
        ] {
            assert!(Issuer::parse(address).is_ok(), "{address}");
        }
    }

    #[test]
    fn refuses_what_is_not_the_address_of_a_service() {
        for address in [
            "",
            "https://",
            "https://:443/staff",
            "https://login.example.com:99999",
            "https://login.example.com:+443",
            "https://256.256.256.256",
            "https:///staff",
            "https://a<b.com",
            "http://login.example.com",
            "login.example.com",
            "https://login.example.com?a=b",
            "https://login.example.com#a",
            "https://ada:secret@login.example.com",
            "https://login.example.com/my staff",
        ] {
            assert!(Issuer::parse(address).is_err(), "{address}");
        }
    }

    #[test]
    fn php_reads_the_same_audience() {
        for (name, text) in [
            ("api://shop", "'api://shop'"),
            ("l'atelier", r"'l\'atelier'"),
            (r"a\b", r"'a\\b'"),
        ] {
            assert_eq!(Audience::parse(name).unwrap().to_php(), text);
        }
    }

    #[test]
    fn refuses_a_name_that_no_token_has() {
        for name in ["", " ", " shop", "shop ", "sh\nop"] {
            assert!(Audience::parse(name).is_err(), "{name:?}");
        }
    }
}
