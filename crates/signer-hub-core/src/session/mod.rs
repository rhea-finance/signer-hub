use near_crypto::SecretKey;

use crate::crypto::{
    private_key::{decrypt_private_key, parse_near_secret_key},
    startup::verify_startup_password,
};
use crate::{
    embedded::embedded_startup_ciphertext_b64,
    error::SignerHubError,
    signer::{http::HttpSigner, local::LocalNearSigner, traits::TransactionSigner},
    types::{
        InitConfig, InitializedSignerHub, SignTransactionRequest, SignTransactionResponse,
        SignerBackendConfig, SignerMode,
    },
};

#[derive(Debug, Clone)]
pub enum SignerBackend {
    Local(LocalNearSigner),
    Http(HttpSigner),
}

#[derive(Debug, Clone)]
pub struct SignerSession {
    pub initialized: InitializedSignerHub,
    backend: SignerBackend,
}

impl SignerSession {
    pub fn mode(&self) -> &SignerMode {
        &self.initialized.mode
    }

    pub fn sign_transaction(
        &self,
        request: &SignTransactionRequest,
    ) -> Result<SignTransactionResponse, SignerHubError> {
        match &self.backend {
            SignerBackend::Local(signer) => signer.sign_transaction(request),
            SignerBackend::Http(signer) => signer.sign_transaction(request),
        }
    }

    pub async fn sign_transaction_async(
        &self,
        request: &SignTransactionRequest,
    ) -> Result<SignTransactionResponse, SignerHubError> {
        match &self.backend {
            SignerBackend::Local(signer) => signer.sign_transaction(request),
            SignerBackend::Http(signer) => signer.sign_transaction_async(request).await,
        }
    }

    pub fn http_signer_url(&self) -> Option<&str> {
        match &self.backend {
            SignerBackend::Http(signer) => Some(signer.url()),
            SignerBackend::Local(_) => None,
        }
    }

    pub fn http_signer_api_key(&self) -> Option<&str> {
        match &self.backend {
            SignerBackend::Http(signer) => Some(signer.api_key()),
            SignerBackend::Local(_) => None,
        }
    }
}

pub fn initialize_with_embedded_startup(
    config: &InitConfig,
    login_password: &str,
) -> Result<SignerSession, SignerHubError> {
    let startup_ciphertext_b64 = if config.startup_ciphertext_b64.trim().is_empty() {
        embedded_startup_ciphertext_b64()
            .ok_or(SignerHubError::MissingEmbeddedStartupCiphertext)?
            .to_owned()
    } else {
        config.startup_ciphertext_b64.clone()
    };

    initialize(
        &InitConfig {
            startup_ciphertext_b64,
            signer_backend: config.signer_backend.clone(),
        },
        login_password,
    )
}

pub fn initialize(
    config: &InitConfig,
    login_password: &str,
) -> Result<SignerSession, SignerHubError> {
    verify_startup_password(&config.startup_ciphertext_b64, login_password)?;

    match &config.signer_backend {
        SignerBackendConfig::LocalKey {
            signer_account_id,
            encrypted_private_key_b64,
        } => {
            let private_key = decrypt_private_key(encrypted_private_key_b64, login_password)?;
            let secret_key: SecretKey = parse_near_secret_key(&private_key)?;
            let signer = LocalNearSigner::new(signer_account_id, secret_key)?;
            Ok(SignerSession {
                initialized: InitializedSignerHub {
                    mode: SignerMode::LocalKey,
                },
                backend: SignerBackend::Local(signer),
            })
        }
        SignerBackendConfig::Http {
            signer_account_id: _,
            http_signer,
        } => {
            if http_signer.api_key.trim().is_empty() {
                return Err(SignerHubError::MissingHttpSignerApiKey);
            }
            let http_signer = HttpSigner::new(http_signer.clone());
            Ok(SignerSession {
                initialized: InitializedSignerHub {
                    mode: SignerMode::Http,
                },
                backend: SignerBackend::Http(http_signer),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use base64::{Engine as _, engine::general_purpose::STANDARD};

    use crate::{
        crypto::{private_key::encrypt_private_key, startup::encrypt_startup_payload},
        types::{
            FunctionCallActionInput, HttpSignerConfig, InitConfig, SignTransactionRequest,
            SignerBackendConfig, SignerMode, TransactionAction,
        },
    };

    use super::{initialize, initialize_with_embedded_startup};

    #[test]
    fn initializes_http_placeholder_without_private_key() {
        let password = "startup-pass";
        let config = InitConfig {
            startup_ciphertext_b64: encrypt_startup_payload(password).unwrap(),
            signer_backend: SignerBackendConfig::Http {
                signer_account_id: "alice.testnet".to_string(),
                http_signer: HttpSignerConfig {
                    url: "http://127.0.0.1:8080".to_string(),
                    api_key: "test-api-key".to_string(),
                    timeout_ms: 5_000,
                },
            },
        };
        let session = initialize(&config, password).unwrap();
        assert!(matches!(session.mode(), SignerMode::Http));
        assert_eq!(session.http_signer_url(), Some("http://127.0.0.1:8080"));
        assert_eq!(session.http_signer_api_key(), Some("test-api-key"));
    }

    #[test]
    fn rejects_wrong_startup_password() {
        let config = InitConfig {
            startup_ciphertext_b64: encrypt_startup_payload("right-pass").unwrap(),
            signer_backend: SignerBackendConfig::Http {
                signer_account_id: "alice.testnet".to_string(),
                http_signer: HttpSignerConfig {
                    url: "http://127.0.0.1:8080".to_string(),
                    api_key: "test-api-key".to_string(),
                    timeout_ms: 5_000,
                },
            },
        };
        let err = initialize(&config, "wrong-pass").unwrap_err();
        assert!(matches!(
            err,
            crate::error::SignerHubError::StartupPasswordVerificationFailed
        ));
    }

    #[test]
    fn rejects_missing_http_signer_api_key() {
        let password = "startup-pass";
        let config = InitConfig {
            startup_ciphertext_b64: encrypt_startup_payload(password).unwrap(),
            signer_backend: SignerBackendConfig::Http {
                signer_account_id: "alice.testnet".to_string(),
                http_signer: HttpSignerConfig {
                    url: "http://127.0.0.1:8080".to_string(),
                    api_key: String::new(),
                    timeout_ms: 5_000,
                },
            },
        };
        let err = initialize(&config, password).unwrap_err();
        assert!(matches!(
            err,
            crate::error::SignerHubError::MissingHttpSignerApiKey
        ));
    }

    #[test]
    fn rejects_blank_http_signer_api_key() {
        let password = "startup-pass";
        let config = InitConfig {
            startup_ciphertext_b64: encrypt_startup_payload(password).unwrap(),
            signer_backend: SignerBackendConfig::Http {
                signer_account_id: "alice.testnet".to_string(),
                http_signer: HttpSignerConfig {
                    url: "http://127.0.0.1:8080".to_string(),
                    api_key: "   ".to_string(),
                    timeout_ms: 5_000,
                },
            },
        };
        let err = initialize(&config, password).unwrap_err();
        assert!(matches!(
            err,
            crate::error::SignerHubError::MissingHttpSignerApiKey
        ));
    }

    #[test]
    fn initializes_local_mode_with_private_key() {
        let password = "startup-pass";
        let secret_key = near_crypto::SecretKey::from_random(near_crypto::KeyType::ED25519);
        let ciphertext = encrypt_private_key(&secret_key.to_string(), password).unwrap();
        let config = InitConfig {
            startup_ciphertext_b64: encrypt_startup_payload(password).unwrap(),
            signer_backend: SignerBackendConfig::LocalKey {
                signer_account_id: "alice.testnet".to_string(),
                encrypted_private_key_b64: ciphertext,
            },
        };
        let session = initialize(&config, password).unwrap();
        assert!(matches!(session.mode(), SignerMode::LocalKey));
    }

    #[test]
    fn initialize_with_embedded_startup_uses_explicit_runtime_value() {
        let password = "startup-pass";
        let config = InitConfig {
            startup_ciphertext_b64: encrypt_startup_payload(password).unwrap(),
            signer_backend: SignerBackendConfig::Http {
                signer_account_id: "alice.testnet".to_string(),
                http_signer: HttpSignerConfig {
                    url: "http://127.0.0.1:8080".to_string(),
                    api_key: "test-api-key".to_string(),
                    timeout_ms: 5_000,
                },
            },
        };
        let session = initialize_with_embedded_startup(&config, password).unwrap();
        assert!(matches!(session.mode(), SignerMode::Http));
    }

    #[test]
    fn initialize_with_embedded_startup_rejects_missing_embedded_value_when_runtime_is_blank() {
        let config = InitConfig {
            startup_ciphertext_b64: "   ".to_string(),
            signer_backend: SignerBackendConfig::Http {
                signer_account_id: "alice.testnet".to_string(),
                http_signer: HttpSignerConfig {
                    url: "http://127.0.0.1:8080".to_string(),
                    api_key: "test-api-key".to_string(),
                    timeout_ms: 5_000,
                },
            },
        };
        let err = initialize_with_embedded_startup(&config, "startup-pass").unwrap_err();
        assert!(matches!(
            err,
            crate::error::SignerHubError::MissingEmbeddedStartupCiphertext
        ));
    }

    #[tokio::test]
    async fn signs_transaction_async_with_local_signer() {
        let password = "startup-pass";
        let secret_key = near_crypto::SecretKey::from_random(near_crypto::KeyType::ED25519);
        let ciphertext = encrypt_private_key(&secret_key.to_string(), password).unwrap();
        let config = InitConfig {
            startup_ciphertext_b64: encrypt_startup_payload(password).unwrap(),
            signer_backend: SignerBackendConfig::LocalKey {
                signer_account_id: "alice.testnet".to_string(),
                encrypted_private_key_b64: ciphertext,
            },
        };
        let session = initialize(&config, password).unwrap();

        let response = session
            .sign_transaction_async(&SignTransactionRequest {
                signer_account_id: "alice.testnet".to_string(),
                receiver_id: "contract.testnet".to_string(),
                nonce: "1".to_string(),
                recent_block_hash: bs58::encode([7u8; 32]).into_string(),
                actions: vec![TransactionAction::FunctionCall(FunctionCallActionInput {
                    method: "ping".to_string(),
                    args_base64: STANDARD.encode(b"{}"),
                    gas: "30000000000000".to_string(),
                    deposit: "0".to_string(),
                })],
            })
            .await
            .unwrap();

        assert!(!response.payload_hash.is_empty());
        assert!(!response.signed_transaction.is_empty());
    }
}
