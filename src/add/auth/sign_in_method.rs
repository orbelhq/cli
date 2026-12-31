use crate::failure::Failure;

pub(super) const ALL: [SignInMethod; 7] = [
    SignInMethod::SmsOtp,
    SignInMethod::EmailOtp,
    SignInMethod::Pin,
    SignInMethod::Mfa,
    SignInMethod::Passkey,
    SignInMethod::Google,
    SignInMethod::Apple,
];

/// A way to sign in that the package has, beside the password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SignInMethod {
    SmsOtp,
    EmailOtp,
    Pin,
    Mfa,
    Passkey,
    Google,
    Apple,
}

impl SignInMethod {
    pub(super) fn parse_list(names: &str) -> Result<Vec<Self>, Failure> {
        let mut methods = Vec::new();

        for name in names.split(',') {
            let method = Self::parse(name)?;

            if !methods.contains(&method) {
                methods.push(method);
            }
        }

        Ok(methods)
    }

    fn parse(name: &str) -> Result<Self, Failure> {
        ALL.into_iter()
            .find(|method| method.name() == name)
            .ok_or_else(|| {
                Failure::WrongUsage(format!(
                    "\"{name}\" is not a way to sign in. Write one or more of these: {}.",
                    ALL.map(Self::name).join(", ")
                ))
            })
    }

    /// What a person writes after `--with`.
    fn name(self) -> &'static str {
        match self {
            Self::SmsOtp => "sms-otp",
            Self::EmailOtp => "email-otp",
            Self::Pin => "pin",
            Self::Mfa => "mfa",
            Self::Passkey => "passkey",
            Self::Google => "google",
            Self::Apple => "apple",
        }
    }

    /// The method of the class `SignInMethod` of the package.
    pub(super) fn php_name(self) -> &'static str {
        match self {
            Self::SmsOtp => "smsOtp",
            Self::EmailOtp => "emailOtp",
            Self::Pin => "pin",
            Self::Mfa => "mfa",
            Self::Passkey => "passkey",
            Self::Google => "google",
            Self::Apple => "apple",
        }
    }

    pub(super) fn tables(self) -> &'static [&'static str] {
        match self {
            Self::SmsOtp => &["user_phones"],
            Self::EmailOtp => &[],
            Self::Pin => &["pins"],
            Self::Mfa => &["authenticators", "recovery_codes"],
            Self::Passkey => &["passkeys", "passkey_challenges"],
            Self::Google | Self::Apple => &["account_links", "id_token_nonces"],
        }
    }
}
