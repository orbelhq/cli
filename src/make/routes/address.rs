use std::cmp::Reverse;

use crate::check::php_code::Route;
use crate::failure::Failure;
use crate::make::words;

/// The address of one aggregate, such as `/v1/invoices/{invoiceId}`.
#[derive(Clone, Copy)]
pub(in crate::make) struct Address<'code> {
    pub(in crate::make) path: &'code str,
    version: u32,
    after_the_version: &'code str,
}

impl<'code> Address<'code> {
    /// The shortest one, then the one with the usual name, then the newest version.
    pub(super) fn of_one(
        aggregate: &str,
        routes: impl Iterator<Item = &'code Route>,
    ) -> Result<Self, Failure> {
        let end = format!("/{{{}Id}}", words::variable(aggregate));
        let usual = words::address(aggregate) + &end;
        let addresses: Vec<_> = routes
            .filter_map(|route| Self::read(&route.path))
            .filter(|address| address.path.ends_with(&end) && address.identifiers() == 1)
            .collect();
        let best = addresses
            .iter()
            .max_by_key(|address| {
                let is_usual = address.after_the_version == usual;

                (Reverse(address.depth()), is_usual, address.version)
            })
            .ok_or_else(|| {
                Failure::refused(format!(
                    "The routes have no address like /v1/{usual}, so nothing was written."
                ))
            })?;
        let other = addresses.iter().find(|address| {
            address.depth() == best.depth() && address.after_the_version != best.after_the_version
        });

        match other {
            Some(other) if best.after_the_version != usual => Err(Failure::refused(format!(
                "{} and {} both show one {aggregate}, so orbel cannot choose. Nothing was written.",
                best.path, other.path
            ))),
            _ => Ok(*best),
        }
    }

    fn read(path: &'code str) -> Option<Self> {
        let (version, after_the_version) = path.strip_prefix("/v")?.split_once('/')?;

        Some(Self {
            path,
            version: version.parse().ok()?,
            after_the_version,
        })
    }

    /// `invoices`.
    pub(in crate::make) fn several(self) -> &'code str {
        self.path.rsplit('/').nth(1).unwrap_or_default()
    }

    /// The address of another list, in the same version.
    pub(in crate::make) fn beside(self, list: &str) -> String {
        format!("/v{}/{list}", self.version)
    }

    fn depth(self) -> usize {
        self.path.matches('/').count()
    }

    fn identifiers(self) -> usize {
        self.path.matches('{').count()
    }
}
