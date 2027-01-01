use std::ffi::OsString;

use super::package::PackageCode;
use super::requested_methods::RequestedMethods;
use crate::add::domain_name::DomainName;
use crate::failure::Failure;

/// What follows `orbel add auth`.
pub(super) struct Options {
    pub(super) domain: Option<DomainName>,
    pub(super) methods: RequestedMethods,
    pub(super) code: PackageCode,
}

impl Options {
    /// `None` when they are not written as the help says.
    pub(super) fn parse(words: &[OsString]) -> Result<Option<Self>, Failure> {
        let [mut domain, mut methods, mut countries] = [None, None, None];
        let mut code = PackageCode::InVendor;
        let mut words = words.iter();

        while let Some(name) = words.next() {
            if name == "--copy" && code == PackageCode::InVendor {
                code = PackageCode::Copied;
                continue;
            }
            let Some(value) = words.next() else {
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

        let domain = DomainName::parse_option(domain.as_deref(), "orbel add auth")?;
        let methods = RequestedMethods::parse(methods.as_deref(), countries.as_deref())?;

        Ok(Some(Self {
            domain,
            methods,
            code,
        }))
    }
}
