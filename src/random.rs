use std::fs::File;
use std::io::{self, Read};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;

use crate::failure::Failure;

const KEY_LENGTH: usize = 32;
/// The settings of the core that hold a key.
pub(crate) const KEYS: [&str; 3] = ["AUTH_KEY", "ENCRYPTION_KEY", "WEBHOOK_SENDING_KEY"];

pub(crate) fn random_number() -> io::Result<u128> {
    random_bytes().map(u128::from_ne_bytes)
}

pub(crate) fn random_keys() -> Result<Vec<(&'static str, String)>, Failure> {
    KEYS.into_iter()
        .map(|name| Ok((name, random_key()?)))
        .collect::<io::Result<_>>()
        .map_err(Failure::during("Cannot make a random key"))
}

/// It has no letter that an address would have to encode.
pub(crate) fn random_password() -> io::Result<String> {
    random_number().map(|number| format!("{number:032x}"))
}

fn random_key() -> io::Result<String> {
    random_bytes::<KEY_LENGTH>().map(|bytes| BASE64_STANDARD.encode(bytes))
}

fn random_bytes<const LENGTH: usize>() -> io::Result<[u8; LENGTH]> {
    let mut bytes = [0; LENGTH];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;

    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_32_bytes_in_base64() {
        let key = BASE64_STANDARD.decode(random_key().unwrap()).unwrap();

        assert_eq!(key.len(), 32);
    }

    #[test]
    fn two_keys_are_never_the_same() {
        assert_ne!(random_key().unwrap(), random_key().unwrap());
    }
}
