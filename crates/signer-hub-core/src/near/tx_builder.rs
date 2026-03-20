use near_crypto::SecretKey;

use crate::{
    error::SignerHubError,
    signer::{local::LocalNearSigner, traits::TransactionSigner},
    types::{NearFinalBlockInfo, SignTransactionRequest, SignTransactionResponse},
};

pub fn sign_near_transaction(
    signer_account_id: &str,
    secret_key: SecretKey,
    request: &SignTransactionRequest,
) -> Result<SignTransactionResponse, SignerHubError> {
    LocalNearSigner::new(signer_account_id, secret_key)?.sign_transaction(request)
}

pub fn derive_nonce(final_block_height: u64, nonce_offset: u64) -> u64 {
    LocalNearSigner::derive_nonce(final_block_height, nonce_offset)
}

pub fn derive_default_nonce(final_block_height: u64) -> u64 {
    LocalNearSigner::derive_nonce(final_block_height, 0)
}

pub fn build_final_block_info(
    final_block_height: u64,
    recent_block_hash: String,
) -> NearFinalBlockInfo {
    NearFinalBlockInfo {
        final_block_height,
        recent_block_hash,
        nonce: derive_default_nonce(final_block_height),
    }
}
