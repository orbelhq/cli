use std::fs::File;
use std::io::{self, Read};

pub(crate) fn random_number() -> io::Result<u128> {
    let mut bytes = [0_u8; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;

    Ok(u128::from_ne_bytes(bytes))
}
