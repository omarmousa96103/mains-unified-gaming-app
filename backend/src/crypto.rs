//! Encryption for platform tokens (AES-256-GCM).
//!
//! The key lives in TOKEN_ENCRYPTION_KEY (an environment variable), never in the database,
//! so a leaked database alone doesn't reveal anyone's PlayStation tokens.
//! Stored format: 12-byte random nonce followed by the ciphertext.

use aes_gcm::{
    aead::{Aead, KeyInit, OsRng},
    AeadCore, Aes256Gcm, Key,
};

pub fn encrypt(key: &[u8; 32], plain: &str) -> anyhow::Result<Vec<u8>> {
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
    let mut out = nonce.to_vec();
    out.extend(cipher.encrypt(&nonce, plain.as_bytes()).map_err(|_| anyhow::anyhow!("encryption failed"))?);
    Ok(out)
}

pub fn decrypt(key: &[u8; 32], data: &[u8]) -> anyhow::Result<String> {
    anyhow::ensure!(data.len() > 12, "encrypted value too short");
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(key));
    let (nonce, body) = data.split_at(12);
    let plain = cipher
        .decrypt(nonce.into(), body)
        .map_err(|_| anyhow::anyhow!("couldn't decrypt (wrong key or damaged data)"))?;
    Ok(String::from_utf8(plain)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_wrong_key() {
        let key = [7u8; 32];
        let sealed = encrypt(&key, "refresh-token-123").unwrap();
        assert_ne!(&sealed[12..], b"refresh-token-123");
        assert_eq!(decrypt(&key, &sealed).unwrap(), "refresh-token-123");
        assert!(decrypt(&[8u8; 32], &sealed).is_err());
        // Same text twice gives different ciphertexts (random nonce).
        assert_ne!(encrypt(&key, "x").unwrap(), encrypt(&key, "x").unwrap());
    }
}
