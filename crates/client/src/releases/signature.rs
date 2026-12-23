use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignatureMismatchError;

/// What the signature says about the bytes, which is signed with them.
pub fn comment(key: &str, bytes: &[u8], signature: &[u8]) -> Result<String, SignatureMismatchError> {
    let check = || {
        let key = PublicKey::from_base64(key).ok()?;
        let signature = Signature::decode(std::str::from_utf8(signature).ok()?).ok()?;
        key.verify(bytes, &signature, false).ok()?;
        Some(signature.trusted_comment().to_owned())
    };
    check().ok_or(SignatureMismatchError)
}

pub fn verify(key: &str, name: &str, archive: &[u8], signature: &[u8]) -> Result<(), SignatureMismatchError> {
    if comment(key, archive, signature)? == name { Ok(()) } else { Err(SignatureMismatchError) }
}

pub fn has_hash(bytes: &[u8], sha256: &str) -> bool {
    let digits = Sha256::digest(bytes).iter().fold(String::new(), |digits, byte| digits + &format!("{byte:02x}"));
    digits == sha256
}

#[cfg(test)]
mod tests {
    use super::super::testing::{keys, sign};
    use super::*;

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
