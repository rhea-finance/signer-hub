use base64::{Engine as _, engine::general_purpose::STANDARD};
use near_crypto::{KeyType, SecretKey};
use signer_hub_core::{
    FunctionCallActionInput, InitConfig, SignTransactionRequest, SignerBackendConfig,
    TransactionAction, TransferActionInput, build_final_block_info, encrypt_private_key,
    encrypt_startup_payload, initialize,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let startup_password = "demo-startup-password";
    let signer_account_id = "alice.testnet";

    let startup_ciphertext_b64 = encrypt_startup_payload(startup_password)?;

    let plaintext_private_key = SecretKey::from_random(KeyType::ED25519).to_string();
    let encrypted_private_key_b64 = encrypt_private_key(&plaintext_private_key, startup_password)?;

    let session = initialize(
        &InitConfig {
            startup_ciphertext_b64,
            signer_backend: SignerBackendConfig::LocalKey {
                signer_account_id: signer_account_id.to_string(),
                encrypted_private_key_b64,
            },
        },
        startup_password,
    )?;

    let final_block = build_final_block_info(1_000, bs58::encode([7u8; 32]).into_string());

    let request = SignTransactionRequest {
        signer_account_id: signer_account_id.to_string(),
        receiver_id: "contract.testnet".to_string(),
        nonce: final_block.nonce.to_string(),
        recent_block_hash: final_block.recent_block_hash,
        actions: vec![
            TransactionAction::Transfer(TransferActionInput {
                deposit: "1".to_string(),
            }),
            TransactionAction::FunctionCall(FunctionCallActionInput {
                method: "ping".to_string(),
                args_base64: STANDARD.encode(b"{}"),
                gas: "30000000000000".to_string(),
                deposit: "0".to_string(),
            }),
        ],
    };

    let response = session.sign_transaction(&request)?;

    println!("payload_hash: {}", response.payload_hash);
    println!("signed_transaction: {}", response.signed_transaction);

    Ok(())
}
