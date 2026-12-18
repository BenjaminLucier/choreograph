//! Public ids and tokens: how a member is addressed and how it proves who it is.
//!
//! Both are random, from the operating system's generator, written in Crockford's base32
//! (lowercase, no padding), which has no `i`, `l`, `o` or `u` to misread. A token is kept only as
//! its SHA-256 hash; the board compares a presented token by hashing it and looking the hash up.

use std::fmt;

use anyhow::{Context, Result};
use sha2::{Digest, Sha256};

const ALPHABET: &[u8; 32] = b"0123456789abcdefghjkmnpqrstvwxyz";

/// The prefix that says a string is a member's id.
const ID_PREFIX: &str = "m_";
/// The characters after the prefix: 30 bits, about a billion ids.
const ID_CHARS: usize = 6;
/// The prefix that says a string is a message's id.
const MESSAGE_PREFIX: &str = "msg_";
/// The characters after the prefix: 50 bits. The id only names a message; its order is the
/// database's `seq`, so nothing about the id has to increase.
const MESSAGE_CHARS: usize = 10;
/// The prefix that says a string is a token, so a leaked one is recognisable.
const TOKEN_PREFIX: &str = "chg_";
/// 256 bits.
const TOKEN_BYTES: usize = 32;

/// A secret that proves who a member is. It prints as `Token(..)` in debug output and never
/// implements `Display`; the one place it is shown is [`Token::expose`].
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Token(String);

impl Token {
    pub(crate) fn generate() -> Result<Self> {
        let mut bytes = [0_u8; TOKEN_BYTES];
        getrandom::fill(&mut bytes).context("reading random bytes")?;
        Ok(Self(format!("{TOKEN_PREFIX}{}", base32(&bytes))))
    }

    /// A token presented by a client, such as the text after `Bearer `.
    pub(crate) fn presented(text: &str) -> Self {
        Self(text.to_owned())
    }

    /// The text, for showing to the operator once.
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }

    /// What the database keeps instead of the token.
    pub(crate) fn hash(&self) -> [u8; 32] {
        Sha256::digest(self.0.as_bytes()).into()
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(..)")
    }
}

/// A new public id, such as `m_7c2k3d`. Nothing makes it unique: the caller retries when the
/// database says it is taken.
pub(crate) fn new_id() -> Result<String> {
    // Four bytes are 32 bits, which is seven characters; the first six are 30 of them.
    let mut bytes = [0_u8; 4];
    getrandom::fill(&mut bytes).context("reading random bytes")?;
    Ok(format!("{ID_PREFIX}{}", &base32(&bytes)[..ID_CHARS]))
}

/// A new message id, such as `msg_7c2k3d9x4f`. Nothing makes it unique: the caller retries when the
/// database says it is taken.
pub(crate) fn new_message_id() -> Result<String> {
    // Seven bytes are 56 bits, which is eleven characters; the first ten are 50 of them.
    let mut bytes = [0_u8; 7];
    getrandom::fill(&mut bytes).context("reading random bytes")?;
    Ok(format!(
        "{MESSAGE_PREFIX}{}",
        &base32(&bytes)[..MESSAGE_CHARS]
    ))
}

/// Crockford's base32 of `bytes`, lowercase, without padding.
fn base32(bytes: &[u8]) -> String {
    let mut text = String::with_capacity((bytes.len() * 8).div_ceil(5));
    let (mut buffer, mut bits) = (0_u32, 0_u32);
    for byte in bytes {
        buffer = (buffer << 8) | u32::from(*byte);
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            text.push(char::from(ALPHABET[((buffer >> bits) & 31) as usize]));
        }
        buffer &= (1 << bits) - 1;
    }
    if bits > 0 {
        text.push(char::from(ALPHABET[((buffer << (5 - bits)) & 31) as usize]));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{ALPHABET, ID_CHARS, Token, base32, new_id, new_message_id};

    /// Whether `text` has the shape of a public id: `m_` and six characters of the alphabet.
    fn is_id(text: &str) -> bool {
        text.strip_prefix("m_").is_some_and(|rest| {
            rest.len() == ID_CHARS && rest.bytes().all(|byte| ALPHABET.contains(&byte))
        })
    }

    #[test]
    fn base32_matches_crockfords_encoding_of_known_bytes() {
        // "foobar" is `MZXW6YTBOI` in RFC 4648's alphabet: the same ten groups of five bits.
        assert_eq!(base32(b"foobar"), "csqpyrk1e8");
        assert_eq!(base32(&[0xff]), "zw");
        assert_eq!(base32(&[]), "");
    }

    #[test]
    fn an_id_is_m_and_six_lowercase_base32_characters() {
        for _ in 0..200 {
            let id = new_id().unwrap();
            assert!(is_id(&id), "{id}");
            assert_eq!(id.len(), 8);
        }
        for bad in [
            "m_7c2k",
            "m_7c2k3dd",
            "x_7c2k3d",
            "m_7C2K3D",
            "m_7c2k3i",
            "m_7c2k3u",
            "",
        ] {
            assert!(!is_id(bad), "{bad}");
        }
    }

    #[test]
    fn a_message_id_is_msg_and_ten_lowercase_base32_characters() {
        for _ in 0..200 {
            let id = new_message_id().unwrap();
            let rest = id.strip_prefix("msg_").unwrap();
            assert_eq!(rest.len(), 10, "{id}");
            assert!(rest.bytes().all(|byte| ALPHABET.contains(&byte)), "{id}");
        }
    }

    #[test]
    fn a_token_is_chg_and_52_base32_characters_and_never_repeats() {
        let first = Token::generate().unwrap();
        let text = first.expose();
        let body = text.strip_prefix("chg_").unwrap();
        assert_eq!(body.len(), 52);
        assert!(
            body.bytes()
                .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase())
        );
        assert_ne!(first, Token::generate().unwrap());
    }

    #[test]
    fn a_token_hashes_to_the_same_bytes_whoever_holds_it() {
        let token = Token::generate().unwrap();
        let presented = Token::presented(token.expose());
        assert_eq!(token.hash(), presented.hash());
        assert_ne!(token.hash(), Token::generate().unwrap().hash());
    }

    #[test]
    fn a_token_never_prints_in_debug_output() {
        let token = Token::generate().unwrap();
        assert!(!format!("{token:?}").contains(token.expose()));
    }
}
