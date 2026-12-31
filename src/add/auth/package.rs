mod composer_manifest;
mod copy;
mod files_before;
mod phpunit_file;
mod vendor_before;

use super::PACKAGE;
use copy::PackageCopy;
use vendor_before::VendorBefore;

use crate::add::composer;
use crate::failure::Failure;
use crate::project::Project;
use crate::watchdog::interruption::Interruption;

/// Where the project reads the code of the package.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum PackageCode {
    InVendor,
    Copied,
}

pub(super) struct Package<'project> {
    pub(super) project: &'project Project,
    pub(super) code: PackageCode,
}

impl Package<'_> {
    /// Every refusal is here, before Composer changes the project.
    pub(super) fn refuse(&self) -> Result<(), Failure> {
        match self.code {
            PackageCode::InVendor => Ok(()),
            PackageCode::Copied => copy::refuse(self.project),
        }
    }

    pub(super) fn install(&self) -> Result<(), Failure> {
        if self.project.has_installed(PACKAGE)? {
            return Ok(());
        }

        composer::require(self.project, PACKAGE)
    }

    /// Gives what the terminal says of it, once nothing else can be refused.
    pub(super) fn copy(&self) -> Result<String, Failure> {
        if self.code == PackageCode::InVendor {
            return Ok(String::new());
        }

        // Composer takes time, and the project can change meanwhile.
        self.refuse()?;
        let root = &self.project.root;
        let interruption = Interruption::listen()?;
        // This is slow, so what the project says of itself is only read afterwards.
        let vendor = VendorBefore::keep(root, &interruption)?;

        match PackageCopy::read(self.project)
            .and_then(|copy| copy.write(&interruption).map(|()| copy.answer()))
        {
            Ok(answer) => Ok(answer + &vendor.forget()),
            Err(failure) => Err(failure.and(vendor.put_back())),
        }
    }
}
