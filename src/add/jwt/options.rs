use std::ffi::OsString;

use super::service::{Audience, Issuer};
use crate::add::domain_name::DomainName;
use crate::failure::Failure;

/// What follows `orbel add jwt`.
pub(super) struct Options {
    pub(super) issuer: Option<Issuer>,
    pub(super) audience: Option<Audience>,
    pub(super) domain: DomainName,
}

impl Options {
    /// `None` when they are not written as the help says.
    pub(super) fn parse(words: &[OsString]) -> Result<Option<Self>, Failure> {
        let Some(words) = words
            .iter()
            .map(|word| word.to_str())
            .collect::<Option<Vec<_>>>()
        else {
            return Ok(None);
        };
        let [mut issuer, mut audience, mut domain] = [None, None, None];

        for pair in words.chunks(2) {
            let [name, value] = pair else {
                return Ok(None);
            };
            let option = match *name {
                "--issuer" => &mut issuer,
                "--audience" => &mut audience,
                "--domain" => &mut domain,
                _ => return Ok(None),
            };

            if option.replace(*value).is_some() {
                return Ok(None);
            }
        }

        Ok(Some(Self {
            issuer: issuer.map(Issuer::parse).transpose()?,
            audience: audience.map(Audience::parse).transpose()?,
            domain: DomainName::parse_option(domain, "orbel add jwt")?
                .unwrap_or_else(DomainName::of_the_users),
        }))
    }
}
