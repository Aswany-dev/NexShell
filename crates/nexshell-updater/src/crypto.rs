use std::fs::File;
use std::io::Read;
use std::path::Path;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::manifest::{UpdateError, UpdateResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignatureStatus {
    Verified,
    UnsignedNotConfigured,
    Invalid,
}

/// Computes lowercase hex SHA-256 of an in-memory byte slice.
pub fn sha256_bytes(data: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(data);
    hex::encode(hasher.finalize())
}

/// Computes lowercase hex SHA-256 of a file using streaming reads for low RAM usage.
pub fn sha256_file(path: &Path) -> UpdateResult<String> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Signs raw manifest bytes using a base64-encoded 32-byte Ed25519 private seed.
pub fn sign_ed25519_manifest(manifest_bytes: &[u8], privkey_b64: &str) -> UpdateResult<String> {
    let raw = BASE64
        .decode(privkey_b64.trim())
        .map_err(|e| UpdateError::InvalidSignature(format!("bad private key encoding: {}", e)))?;
    let seed: [u8; 32] = raw.try_into().map_err(|_| {
        UpdateError::InvalidSignature("Ed25519 private seed must be 32 bytes".into())
    })?;
    let signing_key = SigningKey::from_bytes(&seed);
    let sig = signing_key.sign(manifest_bytes);
    Ok(BASE64.encode(sig.to_bytes()))
}

/// Verifies raw manifest bytes against a detached base64 Ed25519 signature and base64 public key.
pub fn verify_ed25519_signature(
    manifest_bytes: &[u8],
    sig_b64: &str,
    pubkey_b64: &str,
) -> UpdateResult<()> {
    let pk_raw = BASE64
        .decode(pubkey_b64.trim())
        .map_err(|e| UpdateError::InvalidSignature(format!("bad public key encoding: {}", e)))?;
    let pk_bytes: [u8; 32] = pk_raw
        .try_into()
        .map_err(|_| UpdateError::InvalidSignature("Ed25519 public key must be 32 bytes".into()))?;
    let verifying_key = VerifyingKey::from_bytes(&pk_bytes)
        .map_err(|e| UpdateError::InvalidSignature(format!("invalid public key: {}", e)))?;

    let sig_raw = BASE64
        .decode(sig_b64.trim())
        .map_err(|e| UpdateError::InvalidSignature(format!("bad signature encoding: {}", e)))?;
    let sig_bytes: [u8; 64] = sig_raw
        .try_into()
        .map_err(|_| UpdateError::InvalidSignature("Ed25519 signature must be 64 bytes".into()))?;
    let sig = Signature::from_bytes(&sig_bytes);

    verifying_key.verify(manifest_bytes, &sig).map_err(|_| {
        UpdateError::InvalidSignature("signature does not match manifest payload".into())
    })
}
