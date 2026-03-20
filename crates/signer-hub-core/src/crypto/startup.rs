use age::secrecy::SecretString;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use chrono::Utc;
use zeroize::Zeroizing;

use crate::{error::SignerHubError, types::StartupPayload};

const STARTUP_PURPOSE: &str = "signer-hub-startup-check";

pub fn encrypt_startup_payload(password: &str) -> Result<String, SignerHubError> {
    let payload = StartupPayload {
        v: 1,
        purpose: STARTUP_PURPOSE.to_string(),
        created_at: Utc::now().to_rfc3339(),
    };
    let plaintext = serde_json::to_vec(&payload)
        .map_err(|err| SignerHubError::Serialization(err.to_string()))?;
    encrypt_bytes(&plaintext, password).map(|ciphertext| STANDARD.encode(ciphertext))
}

pub fn verify_startup_password(
    startup_ciphertext_b64: &str,
    password: &str,
) -> Result<(), SignerHubError> {
    let decrypted = decrypt_b64_to_bytes(startup_ciphertext_b64, password)
        .map_err(|_| SignerHubError::StartupPasswordVerificationFailed)?;
    let payload: StartupPayload =
        serde_json::from_slice(&decrypted).map_err(|_| SignerHubError::InvalidStartupPayload)?;
    if payload.v != 1 || payload.purpose != STARTUP_PURPOSE {
        return Err(SignerHubError::InvalidStartupPayload);
    }
    Ok(())
}

pub fn encrypt_bytes(plaintext: &[u8], password: &str) -> Result<Vec<u8>, SignerHubError> {
    let passphrase = SecretString::from(password.to_owned());
    let recipient = age::scrypt::Recipient::new(passphrase);
    age::encrypt(&recipient, plaintext).map_err(|_| SignerHubError::InvalidStartupCiphertext)
}

pub fn decrypt_b64_to_bytes(
    ciphertext_b64: &str,
    password: &str,
) -> Result<Zeroizing<Vec<u8>>, SignerHubError> {
    let encrypted = STANDARD
        .decode(ciphertext_b64)
        .map_err(|_| SignerHubError::InvalidStartupCiphertext)?;
    let passphrase = SecretString::from(password.to_owned());
    let identity = age::scrypt::Identity::new(passphrase);
    let decrypted = age::decrypt(&identity, &encrypted)
        .map_err(|_| SignerHubError::StartupPasswordVerificationFailed)?;
    Ok(Zeroizing::new(decrypted))
}

#[cfg(test)]
mod tests {
    use super::{encrypt_startup_payload, verify_startup_password};

    #[test]
    fn startup_payload_round_trip() {
        let password = "correct horse battery staple";
        let ciphertext = encrypt_startup_payload(password).unwrap();
        verify_startup_password(&ciphertext, password).unwrap();
    }

    #[test]
    fn startup_payload_rejects_wrong_password() {
        let ciphertext = encrypt_startup_payload("right-pass").unwrap();
        let err = verify_startup_password(&ciphertext, "wrong-pass").unwrap_err();
        assert!(matches!(
            err,
            crate::error::SignerHubError::StartupPasswordVerificationFailed
        ));
    }
}
