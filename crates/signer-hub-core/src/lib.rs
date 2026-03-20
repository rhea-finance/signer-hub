pub mod crypto;
pub mod embedded;
pub mod error;
pub mod near;
pub mod session;
pub mod signer;
pub mod types;

pub use crypto::password::generate_random_passphrase;
pub use crypto::private_key::{decrypt_private_key, encrypt_private_key, parse_near_secret_key};
pub use crypto::startup::{encrypt_startup_payload, verify_startup_password};
pub use embedded::embedded_startup_ciphertext_b64;
pub use error::SignerHubError;
pub use near::{
    rpc::{fetch_final_block_info, fetch_final_block_info_async},
    tx_builder::{
        build_final_block_info, derive_default_nonce, derive_nonce, sign_near_transaction,
    },
};
pub use session::{SignerSession, initialize, initialize_with_embedded_startup};
pub use signer::traits::TransactionSigner;
pub use types::{
    FunctionCallActionInput, HttpSignerConfig, InitConfig, InitializedSignerHub,
    NearFinalBlockInfo, SignTransactionRequest, SignTransactionResponse, SignerBackendConfig,
    SignerMode, StartupPayload, TransactionAction, TransferActionInput,
};
