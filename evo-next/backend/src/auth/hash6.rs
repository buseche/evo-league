use blowfish::cipher::generic_array::GenericArray;
use blowfish::cipher::{BlockEncrypt, KeyInit};
use blowfish::Blowfish;
use byteorder::BigEndian;
use md5::{Digest, Md5};

/// Public protocol constant shared with Sixserver (gethash.py) and the legacy PHP
/// `evo_gethash`; it is not a secret and must never change or existing hash6 values break.
const BLOWFISH_KEY_HEX: &str = "27501fd04e6b82c831024dac5c6305221974deb9388a21901d576cbbe2f377ef23d75486010f37819afe6c321a0146d21544ec365bf7289a";

const SERIAL_LEN: usize = 20;
const PADDED_SERIAL_LEN: usize = 36;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Hash6Error {
    #[error("serial must be 20 letters or digits")]
    InvalidSerial,
    #[error("md5 value must be 32 hex characters")]
    InvalidMd5,
}

/// Mirrors makeHash() in md5.js: strip whitespace and dashes, uppercase, require 20 [A-Z0-9].
pub fn normalize_serial(raw: &str) -> Result<String, Hash6Error> {
    let s: String = raw
        .trim()
        .chars()
        .filter(|c| *c != '-')
        .collect::<String>()
        .to_ascii_uppercase();
    let valid = s.len() == SERIAL_LEN && s.bytes().all(|b| b.is_ascii_alphanumeric());
    if valid {
        Ok(s)
    } else {
        Err(Hash6Error::InvalidSerial)
    }
}

/// Equivalent of evo_gethash(): Blowfish-ECB over the 16 raw md5 bytes (not the 32 ascii
/// chars), big-endian, key as 56 raw bytes, output as lowercase hex.
pub fn encrypt_md5_hex(md5_hex: &str) -> Result<String, Hash6Error> {
    let mut data: [u8; 16] = hex::decode(md5_hex.trim())
        .ok()
        .and_then(|v| v.try_into().ok())
        .ok_or(Hash6Error::InvalidMd5)?;
    let key = hex::decode(BLOWFISH_KEY_HEX).expect("constant key is valid hex");
    let cipher = Blowfish::<BigEndian>::new_from_slice(&key).expect("constant key length is valid");
    for block in data.chunks_exact_mut(8) {
        cipher.encrypt_block(GenericArray::from_mut_slice(block));
    }
    Ok(hex::encode(data))
}

/// hash6 as stored in weblm_players and matched by Sixserver on game login.
pub fn compute_hash6(serial: &str, name: &str, password: &str) -> Result<String, Hash6Error> {
    let serial = normalize_serial(serial)?;
    let mut input = serial.into_bytes();
    input.resize(PADDED_SERIAL_LEN, 0);
    input.extend_from_slice(name.as_bytes());
    input.push(b'-');
    input.extend_from_slice(password.as_bytes());
    encrypt_md5_hex(&hex::encode(Md5::digest(&input)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Generated with the Python logic of Sixserver/lib/fiveserver/gethash.py (python3 port)
    /// combined with the md5 recipe of http/js/md5.js makeHash().
    const FIXTURES: &[(&str, &str, &str, &str)] = &[
        (
            "ABCD-EFGH-IJKL-MNOP-QRST",
            "Bryan",
            "password1",
            "5d95eddb1f7a0f20e480991a1de779b8",
        ),
        (
            "abcdefghij0123456789",
            "a",
            "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx",
            "f13c483a9a99753045bc4c503505987b",
        ),
        (
            "0123456789ABCDEFGHIJ",
            "Player_One.x-y",
            "p@ss w0rd!",
            "ef02d016ef28d12d1b779110632fb895",
        ),
        (
            "ZZZZZ-ZZZZZ-ZZZZZ-ZZZZZ",
            "Zed",
            "Contrase\u{f1}a1",
            "9f08fe0dcc75834317fc158b37696cad",
        ),
        (
            "A1B2C3D4E5F6G7H8I9J0",
            "Name20CharsLongXXXXX",
            "12345678",
            "a960c7c31a7a747ead5592ab908fa650",
        ),
    ];

    #[test]
    fn known_vector_for_blowfish_step() {
        assert_eq!(
            encrypt_md5_hex("c9bfba2cb510247c7fce25a67d23ac9b").unwrap(),
            "1dd562bc83e2748511e1d8cec4d27094"
        );
    }

    #[test]
    fn matches_python_reference_fixtures() {
        for (serial, name, pw, want) in FIXTURES {
            assert_eq!(&compute_hash6(serial, name, pw).unwrap(), want, "{name}");
        }
    }

    #[test]
    fn dashes_case_and_padding_do_not_change_result() {
        let a = compute_hash6("abcd-efgh-ijkl-mnop-qrst", "Bryan", "password1");
        let b = compute_hash6("  ABCDEFGHIJKLMNOPQRST ", "Bryan", "password1");
        assert_eq!(a, b);
    }

    #[test]
    fn normalize_accepts_and_rejects() {
        assert_eq!(
            normalize_serial("ab-cd 12").unwrap_err(),
            Hash6Error::InvalidSerial
        );
        assert_eq!(normalize_serial("").unwrap_err(), Hash6Error::InvalidSerial);
        assert_eq!(
            normalize_serial(&"A".repeat(21)).unwrap_err(),
            Hash6Error::InvalidSerial
        );
        assert_eq!(
            normalize_serial("ABCDEFGHIJKLMNOPQR!T").unwrap_err(),
            Hash6Error::InvalidSerial
        );
        assert_eq!(
            normalize_serial(" abcd-efgh-ijkl-mnop-qrst ").unwrap(),
            "ABCDEFGHIJKLMNOPQRST"
        );
    }

    #[test]
    fn rejects_malformed_md5() {
        assert_eq!(encrypt_md5_hex("zz").unwrap_err(), Hash6Error::InvalidMd5);
        assert_eq!(
            encrypt_md5_hex(&"g".repeat(32)).unwrap_err(),
            Hash6Error::InvalidMd5
        );
        assert_eq!(
            encrypt_md5_hex(&"a".repeat(30)).unwrap_err(),
            Hash6Error::InvalidMd5
        );
    }

    #[test]
    fn invalid_serial_is_an_error() {
        assert!(compute_hash6("short", "n", "password1").is_err());
    }
}
