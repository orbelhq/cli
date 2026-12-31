use std::ffi::OsString;

use super::domain_name::DomainName;
use super::requested_methods::RequestedMethods;
use crate::failure::Failure;

/// What follows `orbel add auth`.
pub(super) struct Options {
    pub(super) domain: Option<DomainName>,
    pub(super) methods: RequestedMethods,
}

impl Options {
    /// `None` when they are not written as the help says.
    pub(super) fn parse(words: &[OsString]) -> Result<Option<Self>, Failure> {
        let [mut domain, mut methods, mut countries] = [None, None, None];

        for pair in words.chunks(2) {
            let [name, value] = pair else {
                return Ok(None);
            };
            let option = match name.to_string_lossy().as_ref() {
                "--domain" => &mut domain,
                "--with" => &mut methods,
                "--countries" => &mut countries,
                _ => return Ok(None),
            };

            if option.replace(value.to_string_lossy()).is_some() {
                return Ok(None);
            }
        }

        let domain = domain.as_deref().map(DomainName::parse).transpose()?;
        let methods = RequestedMethods::parse(methods.as_deref(), countries.as_deref())?;

        Ok(Some(Self { domain, methods }))
    }
}
