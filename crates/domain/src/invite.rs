use std::{fmt, time::Duration};

use sha2::{Digest as _, Sha256};

/// How long an invite can be used for after it is created.
pub const INVITE_LIFETIME: Duration = Duration::from_hours(24 * 14);

const CROCKFORD_BASE32: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

const LENGTH: usize = 8;

/// An invite code in canonical form: 8 upper-case Crockford base32 symbols.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct InviteCode(String);

impl InviteCode {
    /// The code spelling out `bytes`, 5 bits per symbol. Pass random bytes.
    pub fn from_bytes(bytes: [u8; 5]) -> Self {
        let bits = bytes
            .iter()
            .fold(0_u64, |bits, byte| (bits << 8) | u64::from(*byte));
        let code = (0..LENGTH)
            .rev()
            .map(|index| {
                let symbol = (bits >> (index * 5)) & 0b1_1111;
                CROCKFORD_BASE32
                    .get(usize::try_from(symbol).unwrap_or_default())
                    .map_or('0', |byte| char::from(*byte))
            })
            .collect();
        Self(code)
    }

    /// Reads a code as a person might type it: surrounding space, hyphens and
    /// spaces between symbols, lower case, and the letters Crockford reads as
    /// digits (`I` and `L` as `1`, `O` as `0`) are all accepted. `None` when it
    /// can't be a code.
    pub fn parse(input: &str) -> Option<Self> {
        let mut code = String::with_capacity(LENGTH);
        for ch in input.chars().filter(|ch| !matches!(ch, '-' | ' ')) {
            let symbol = match ch.to_ascii_uppercase() {
                'I' | 'L' => '1',
                'O' => '0',
                other => other,
            };
            let Ok(byte) = u8::try_from(symbol) else {
                return None;
            };
            if !CROCKFORD_BASE32.contains(&byte) {
                return None;
            }
            code.push(symbol);
        }
        (code.chars().count() == LENGTH).then_some(Self(code))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The SHA-256 of the canonical code: what the database stores and looks up.
    pub fn hash(&self) -> CodeHash {
        CodeHash(Sha256::digest(self.0.as_bytes()).0)
    }
}

impl fmt::Display for InviteCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Keeps codes out of logs.
impl fmt::Debug for InviteCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("InviteCode(..)")
    }
}

/// The SHA-256 of an [`InviteCode`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CodeHash([u8; 32]);

impl CodeHash {
    pub const fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    pub const fn as_bytes(&self) -> &[u8; 32] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_spell_out_their_bytes_five_bits_at_a_time() {
        assert_eq!(InviteCode::from_bytes([0; 5]).as_str(), "00000000");
        assert_eq!(InviteCode::from_bytes([0xff; 5]).as_str(), "ZZZZZZZZ");
        let symbols = |bits: u64| {
            let bytes = bits.to_be_bytes();
            InviteCode::from_bytes([bytes[3], bytes[4], bytes[5], bytes[6], bytes[7]])
        };
        assert_eq!(
            symbols(0b00001_00010_00011_00100_00101_00110_00111_01000).as_str(),
            "12345678"
        );
        assert_eq!(
            symbols(0b10000_10001_10010_10011_10100_10101_10110_10111).as_str(),
            "GHJKMNPQ"
        );
    }

    #[test]
    fn typed_codes_are_read_forgivingly() {
        for input in [
            "ABCD2345",
            "abcd2345",
            " AbCd-2345 ",
            "ABCD 2345",
            "AB-CD-23-45",
        ] {
            assert_eq!(
                InviteCode::parse(input).map(|code| code.0),
                Some("ABCD2345".to_owned()),
                "{input:?}"
            );
        }
        assert_eq!(
            InviteCode::parse("IL0O1234").map(|code| code.0),
            Some("11001234".to_owned())
        );
    }

    #[test]
    fn things_that_cant_be_codes_are_refused() {
        for input in [
            "",
            "ABCD234",
            "ABCD23456",
            "ABCU2345",
            "ABCD_234",
            "ABCD234é",
            "ＡBCD2345",
        ] {
            assert_eq!(InviteCode::parse(input), None, "{input:?}");
        }
    }

    #[test]
    fn every_generated_code_parses_back() {
        for byte in 0..=u8::MAX {
            let code = InviteCode::from_bytes([byte, byte ^ 0x5a, byte, !byte, byte]);
            assert_eq!(InviteCode::parse(code.as_str()), Some(code));
        }
    }

    #[test]
    fn the_hash_is_the_sha256_of_the_canonical_code() {
        let typed = InviteCode::parse("abcd-2345").unwrap();
        let canonical = InviteCode::parse("ABCD2345").unwrap();
        assert_eq!(typed.hash(), canonical.hash());
        assert_eq!(
            hex(canonical.hash().as_bytes()),
            "a00d76646eba91b057841554d5c8334f498dc592ed744bce404f21fe271cd36e"
        );
    }

    #[test]
    fn debug_output_hides_the_code() {
        let code = InviteCode::parse("ABCD2345").unwrap();
        assert_eq!(format!("{code:?}"), "InviteCode(..)");
    }

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().fold(String::new(), |mut hex, byte| {
            use std::fmt::Write as _;
            write!(hex, "{byte:02x}").unwrap();
            hex
        })
    }
}
