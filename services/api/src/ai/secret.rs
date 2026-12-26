//! Encrypts the provider's key, so that a copy of the database alone does not reveal it.

use aws_lc_rs::aead::{AES_256_GCM, Aad, NONCE_LEN, Nonce, RandomizedNonceKey};
use base64::{Engine, engine::general_purpose::STANDARD};

/// Has no `Debug`, so that it cannot be printed by accident.
#[derive(Clone)]
pub struct Secret([u8; 32]);

impl Secret {
    #[must_use]
    pub fn new(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// 32 bytes in Base64.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        STANDARD.decode(text.trim()).ok()?.try_into().ok().map(Self)
    }

    fn key(&self) -> Option<RandomizedNonceKey> {
        RandomizedNonceKey::new(&AES_256_GCM, &self.0).ok()
    }

    /// `place` must be the same when opening it: the provider and address that the key belongs to.
    pub(super) fn seal(&self, text: &str, place: &str) -> Option<Vec<u8>> {
        let mut data = text.as_bytes().to_vec();
        let nonce = self.key()?.seal_in_place_append_tag(Aad::from(place), &mut data).ok()?;
        Some([nonce.as_ref().as_slice(), &data].concat())
    }

    pub(super) fn open(&self, sealed: &[u8], place: &str) -> Option<String> {
        let (nonce, data) = sealed.split_at_checked(NONCE_LEN)?;
        let mut data = data.to_vec();
        let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
        let plain = self.key()?.open_in_place(nonce, Aad::from(place), &mut data).ok()?;
        String::from_utf8(plain.to_vec()).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_opens_only_with_its_secret_and_place() {
        let (one, two) = (Secret::new([1; 32]), Secret::new([2; 32]));
        let sealed = one.seal("invented-key", "GOOGLE ").unwrap();
        assert!(!sealed.windows(8).any(|part| part == b"invented"));
        assert_ne!(one.seal("invented-key", "GOOGLE "), Some(sealed.clone()));
        assert_eq!(one.open(&sealed, "GOOGLE ").as_deref(), Some("invented-key"));
        assert_eq!(one.open(&sealed, "COMPATIBLE https://other.example"), None);
        assert_eq!(two.open(&sealed, "GOOGLE "), None);
        assert_eq!(one.open(&sealed[..5], "GOOGLE "), None);
    }

    #[test]
    fn the_secret_has_32_bytes() {
        assert!(Secret::parse(&STANDARD.encode([7; 32])).is_some());
        for bad in ["", "short", &STANDARD.encode([7; 31]), &STANDARD.encode([7; 33])] {
            assert!(Secret::parse(bad).is_none(), "{bad}");
        }
    }
}
