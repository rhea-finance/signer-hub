use thiserror::Error;

#[derive(Debug, Error)]
pub enum SignerHubError {
    #[error("invalid startup ciphertext")]
    InvalidStartupCiphertext,
    #[error("startup password verification failed")]
    StartupPasswordVerificationFailed,
    #[error("invalid startup payload")]
    InvalidStartupPayload,
    #[error("private key decryption failed")]
    PrivateKeyDecryptionFailed,
    #[error("private key parse failed: {0}")]
    PrivateKeyParseFailed(String),
    #[error("unsupported receiver id: {0}")]
    InvalidReceiverId(String),
    #[error("unsupported signer account id: {0}")]
    InvalidSignerAccountId(String),
    #[error("embedded startup ciphertext is missing and startup_ciphertext_b64 was not provided")]
    MissingEmbeddedStartupCiphertext,
    #[error("http_signer.api_key is required when using the HTTP signer backend")]
    MissingHttpSignerApiKey,
    #[error("invalid nonce")]
    InvalidNonce,
    #[error("invalid recent block hash")]
    InvalidRecentBlockHash,
    #[error("invalid function-call args_base64")]
    InvalidArgsBase64,
    #[error("invalid decimal value for {field}")]
    InvalidDecimalField { field: &'static str },
    #[error("unsupported action kind for backend: {0}")]
    UnsupportedActionKind(&'static str),
    #[error("http signer currently supports exactly one FunctionCall action")]
    HttpSignerActionRestriction,
    #[error("http signer request failed: {0}")]
    HttpSignerRequestFailed(String),
    #[error("http signer returned an invalid response: {0}")]
    HttpSignerInvalidResponse(String),
    #[error("http signer returned a JSON-RPC error: {0}")]
    HttpSignerRpcError(String),
    #[error("near rpc request failed: {0}")]
    NearRpcRequestFailed(String),
    #[error("near rpc returned an invalid response: {0}")]
    NearRpcInvalidResponse(String),
    #[error("near rpc returned a JSON-RPC error: {0}")]
    NearRpcError(String),
    #[error("transaction signing failed: {0}")]
    TransactionSignFailed(String),
    #[error("serialization failed: {0}")]
    Serialization(String),
}
