//! SHA-256, Ed25519 signatures and secure random bytes.

use ed25519_dalek::{Signature as DalekSignature, Signer, SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

/// A SHA-256 digest.
pub type Hash = [u8; 32];
/// An Ed25519 public key.
pub type PublicKey = [u8; 32];
/// An Ed25519 signature.
pub type Signature = [u8; 64];

/// SHA-256 of the concatenation of `parts`.
pub fn sha256(parts: &[&[u8]]) -> Hash {
    let mut h = Sha256::new();
    for p in parts {
        h.update(p);
    }
    h.finalize().into()
}

/// 32 bytes from the operating system's cryptographic random generator.
pub fn random_32() -> Hash {
    let mut b = [0u8; 32];
    getrandom::getrandom(&mut b).expect("the system random generator failed");
    b
}

/// A player's Ed25519 key pair, kept by that player only.
#[derive(Clone)]
pub struct KeyPair {
    key: SigningKey,
}

impl KeyPair {
    pub fn generate() -> Self {
        Self::from_secret(random_32())
    }

    pub fn from_secret(secret: [u8; 32]) -> Self {
        Self {
            key: SigningKey::from_bytes(&secret),
        }
    }

    pub fn secret(&self) -> [u8; 32] {
        self.key.to_bytes()
    }

    pub fn public(&self) -> PublicKey {
        self.key.verifying_key().to_bytes()
    }

    pub fn sign(&self, msg: &[u8]) -> Signature {
        self.key.sign(msg).to_bytes()
    }
}

impl std::fmt::Debug for KeyPair {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "KeyPair({})", hex(&self.public()))
    }
}

/// Checks an Ed25519 signature, rejecting malleable or weak keys.
pub fn verify(public: &PublicKey, msg: &[u8], sig: &Signature) -> bool {
    match VerifyingKey::from_bytes(public) {
        Ok(vk) => vk
            .verify_strict(msg, &DalekSignature::from_bytes(sig))
            .is_ok(),
        Err(_) => false,
    }
}

/// Lowercase hexadecimal, for logs and errors.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
