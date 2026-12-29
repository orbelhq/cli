use std::fs::File;
use std::io::{self, Read};

use base64::Engine;
use base64::prelude::BASE64_STANDARD;

const KEY_LENGTH: usize = 32;

pub(crate) fn random_number() -> io::Result<u128> {
    random_bytes().map(u128::from_ne_bytes)
}

pub(crate) fn random_key() -> io::Result<String> {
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
