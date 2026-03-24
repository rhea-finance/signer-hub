use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitConfig {
    pub startup_ciphertext_b64: String,
    pub signer_backend: SignerBackendConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SignerBackendConfig {
    LocalKey {
        signer_account_id: String,
        encrypted_private_key_b64: String,
    },
    Http {
        signer_account_id: String,
        http_signer: HttpSignerConfig,
    },
}

impl SignerBackendConfig {
    pub fn signer_account_id(&self) -> &str {
        match self {
            SignerBackendConfig::LocalKey {
                signer_account_id, ..
            } => signer_account_id,
            SignerBackendConfig::Http {
                signer_account_id, ..
            } => signer_account_id,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpSignerConfig {
    pub url: String,
    pub api_key: String,
    pub timeout_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupPayload {
    pub v: u8,
    pub purpose: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InitializedSignerHub {
    pub mode: SignerMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SignerMode {
    LocalKey,
    Http,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignTransactionRequest {
    pub signer_account_id: String,
    pub receiver_id: String,
    pub nonce: String,
    pub recent_block_hash: String,
    pub actions: Vec<TransactionAction>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum TransactionAction {
    FunctionCall(FunctionCallActionInput),
    Transfer(TransferActionInput),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionCallActionInput {
    pub method: String,
    pub args_base64: String,
    pub gas: String,
    pub deposit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferActionInput {
    pub deposit: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignTransactionResponse {
    pub payload_hash: String,
    pub signed_transaction: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct NearFinalBlockInfo {
    pub final_block_height: u64,
    pub recent_block_hash: String,
    pub nonce: u64,
}
