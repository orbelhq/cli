use super::countries::Countries;
use super::sign_in_method::SignInMethod;
use crate::failure::Failure;

/// What `--with` and `--countries` ask for.
pub(super) struct RequestedMethods {
    pub(super) methods: Vec<SignInMethod>,
    countries: Option<Countries>,
}

impl RequestedMethods {
    pub(super) fn parse(names: Option<&str>, countries: Option<&str>) -> Result<Self, Failure> {
        let requested = Self {
            methods: names.map_or(Ok(Vec::new()), SignInMethod::parse_list)?,
            countries: countries.map(Countries::parse).transpose()?,
        };

        if requested.countries.is_some() && !requested.sends_sms() {
            return Err(Failure::WrongUsage(
                "--countries only goes with sms-otp, like: orbel add auth --with sms-otp \
                 --countries CI,FR"
                    .to_owned(),
            ));
        }

        Ok(requested)
    }

    /// Asks the person for those that no option gives.
    pub(super) fn with_countries(mut self) -> Result<Self, Failure> {
        if self.sends_sms() && self.countries.is_none() {
            self.countries = Some(Countries::ask()?);
        }

        Ok(self)
    }

    /// What the method receives in PHP.
    pub(super) fn arguments(&self, method: SignInMethod) -> String {
        self.countries
            .as_ref()
            .filter(|_| method == SignInMethod::SmsOtp)
            .map(Countries::arguments)
            .unwrap_or_default()
    }

    fn sends_sms(&self) -> bool {
        self.methods.contains(&SignInMethod::SmsOtp)
    }
}
