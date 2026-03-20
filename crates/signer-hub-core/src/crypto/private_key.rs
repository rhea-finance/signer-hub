use std::str::FromStr;

use near_crypto::SecretKey;
use zeroize::Zeroizing;

use crate::{
    crypto::startup::{decrypt_b64_to_bytes, encrypt_bytes},
    error::SignerHubError,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};

pub fn encrypt_private_key(private_key: &str, password: &str) -> Result<String, SignerHubError> {
    encrypt_bytes(private_key.as_bytes(), password).map(|ciphertext| STANDARD.encode(ciphertext))
}

pub fn decrypt_private_key(
    ciphertext_b64: &str,
    password: &str,
) -> Result<Zeroizing<String>, SignerHubError> {
    let decrypted = decrypt_b64_to_bytes(ciphertext_b64, password)
        .map_err(|_| SignerHubError::PrivateKeyDecryptionFailed)?;
    String::from_utf8(decrypted.to_vec())
        .map(Zeroizing::new)
        .map_err(|_| SignerHubError::PrivateKeyDecryptionFailed)
}

pub fn parse_near_secret_key(private_key: &str) -> Result<SecretKey, SignerHubError> {
    SecretKey::from_str(private_key)
        .map_err(|err| SignerHubError::PrivateKeyParseFailed(err.to_string()))
}

#[cfg(test)]
mod tests {
    use super::{decrypt_private_key, encrypt_private_key};

    #[test]
    fn private_key_round_trip() {
        let plaintext = "ed25519:EXAMPLE_SECRET_KEY";
        let password = "demo-pass";
        let ciphertext = encrypt_private_key(plaintext, password).unwrap();
        let decrypted = decrypt_private_key(&ciphertext, password).unwrap();
        assert_eq!(&*decrypted, plaintext);
    }
}
