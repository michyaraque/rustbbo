use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignatureMismatchError;

pub fn verify(key: &str, name: &str, archive: &[u8], signature: &[u8]) -> Result<(), SignatureMismatchError> {
    let check = || {
        let key = PublicKey::from_base64(key).ok()?;
        let signature = Signature::decode(std::str::from_utf8(signature).ok()?).ok()?;
        key.verify(archive, &signature, false).ok()?;
        (signature.trusted_comment() == name).then_some(())
    };
    check().ok_or(SignatureMismatchError)
}

pub fn has_hash(bytes: &[u8], sha256: &str) -> bool {
    let digits = Sha256::digest(bytes).iter().fold(String::new(), |digits, byte| digits + &format!("{byte:02x}"));
    digits == sha256
}

#[cfg(test)]
pub mod tests {
    use std::io::Cursor;

    use minisign::{KeyAlgorithm, KeyPair};

    use super::*;

    pub fn keys() -> KeyPair {
        KeyPair::generate_unencrypted_keypair(KeyAlgorithm::Ed25519).expect("a key pair for this test")
    }

    pub fn sign(keys: &KeyPair, name: &str, archive: &[u8]) -> Vec<u8> {
        minisign::sign(Some(&keys.pk), &keys.sk, Cursor::new(archive), Some(name), None).expect("a signature").into_string().into_bytes()
    }

    #[test]
    fn a_signature_covers_the_bytes_and_the_name() {
        let (own, other) = (keys(), keys());
        let key = own.pk.to_base64();
        let signature = sign(&own, "app-v1.2.3.zip", b"archive");
        assert_eq!(verify(&key, "app-v1.2.3.zip", b"archive", &signature), Ok(()));
        assert!(verify(&key, "app-v1.2.3.zip", b"Archive", &signature).is_err());
        assert!(verify(&key, "app-v1.2.4.zip", b"archive", &signature).is_err(), "an old archive under a new name");
        assert!(verify(&key, "app-v1.2.3.zip", b"archive", &sign(&other, "app-v1.2.3.zip", b"archive")).is_err());
        assert!(verify("", "app-v1.2.3.zip", b"archive", &signature).is_err());
        assert!(verify(&key, "app-v1.2.3.zip", b"archive", b"").is_err());
        let renamed = String::from_utf8(signature).expect("text").replace("v1.2.3", "v1.2.4");
        assert!(verify(&key, "app-v1.2.4.zip", b"archive", renamed.as_bytes()).is_err());
    }

    #[test]
    fn a_hash_is_compared_whole() {
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert!(has_hash(b"", empty));
        assert!(!has_hash(b"x", empty));
        assert!(!has_hash(b"", &empty[..62]));
    }
}
