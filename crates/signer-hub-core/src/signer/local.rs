use std::str::FromStr;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use borsh::to_vec;
use near_crypto::{SecretKey, Signer};
use near_primitives::{
    action::{Action, FunctionCallAction, TransferAction},
    hash::CryptoHash,
    transaction::{SignedTransaction, Transaction, TransactionV0},
    types::AccountId,
};

use crate::{
    error::SignerHubError,
    near::codec::encode_base64,
    signer::traits::TransactionSigner,
    types::{
        FunctionCallActionInput, SignTransactionRequest, SignTransactionResponse,
        TransactionAction, TransferActionInput,
    },
};

#[derive(Clone, Debug)]
pub struct LocalNearSigner {
    signer: Signer,
}

impl LocalNearSigner {
    pub fn new(signer_account_id: &str, secret_key: SecretKey) -> Result<Self, SignerHubError> {
        let account_id = AccountId::from_str(signer_account_id)
            .map_err(|_| SignerHubError::InvalidSignerAccountId(signer_account_id.to_owned()))?;
        Ok(Self {
            signer: near_crypto::InMemorySigner::from_secret_key(account_id, secret_key),
        })
    }

    pub fn derive_nonce(final_block_height: u64, nonce_offset: u64) -> u64 {
        final_block_height * 10u64.pow(6) + nonce_offset
    }

    fn parse_receiver_id(receiver_id: &str) -> Result<AccountId, SignerHubError> {
        AccountId::from_str(receiver_id)
            .map_err(|_| SignerHubError::InvalidReceiverId(receiver_id.to_owned()))
    }

    fn parse_recent_block_hash(recent_block_hash: &str) -> Result<CryptoHash, SignerHubError> {
        let bytes = bs58::decode(recent_block_hash)
            .into_vec()
            .map_err(|_| SignerHubError::InvalidRecentBlockHash)?;
        if bytes.len() != 32 {
            return Err(SignerHubError::InvalidRecentBlockHash);
        }
        let mut hash = [0u8; 32];
        hash.copy_from_slice(&bytes);
        Ok(CryptoHash(hash))
    }

    fn parse_nonce(nonce: &str) -> Result<u64, SignerHubError> {
        nonce
            .parse::<u64>()
            .map_err(|_| SignerHubError::InvalidNonce)
    }

    fn parse_u128_decimal(value: &str, field: &'static str) -> Result<u128, SignerHubError> {
        value
            .parse::<u128>()
            .map_err(|_| SignerHubError::InvalidDecimalField { field })
    }

    fn parse_u64_decimal(value: &str, field: &'static str) -> Result<u64, SignerHubError> {
        value
            .parse::<u64>()
            .map_err(|_| SignerHubError::InvalidDecimalField { field })
    }

    fn decode_args_base64(action: &FunctionCallActionInput) -> Result<Vec<u8>, SignerHubError> {
        STANDARD
            .decode(&action.args_base64)
            .map_err(|_| SignerHubError::InvalidArgsBase64)
    }

    fn build_action(action: &TransactionAction) -> Result<Action, SignerHubError> {
        match action {
            TransactionAction::FunctionCall(action) => {
                Ok(Action::FunctionCall(Box::new(FunctionCallAction {
                    method_name: action.method.clone(),
                    args: Self::decode_args_base64(action)?,
                    gas: Self::parse_u64_decimal(&action.gas, "gas")?,
                    deposit: Self::parse_u128_decimal(&action.deposit, "deposit")?,
                })))
            }
            TransactionAction::Transfer(TransferActionInput { deposit }) => {
                Ok(Action::Transfer(TransferAction {
                    deposit: Self::parse_u128_decimal(deposit, "deposit")?,
                }))
            }
        }
    }

    fn build_actions(actions: &[TransactionAction]) -> Result<Vec<Action>, SignerHubError> {
        actions.iter().map(Self::build_action).collect()
    }

    fn payload_hash_hex(transaction: &Transaction) -> String {
        let hash = transaction.get_hash_and_size().0;
        hash.as_bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}

impl TransactionSigner for LocalNearSigner {
    fn sign_transaction(
        &self,
        request: &SignTransactionRequest,
    ) -> Result<SignTransactionResponse, SignerHubError> {
        let signer_id = AccountId::from_str(&request.signer_account_id).map_err(|_| {
            SignerHubError::InvalidSignerAccountId(request.signer_account_id.clone())
        })?;
        if signer_id != self.signer.get_account_id() {
            return Err(SignerHubError::InvalidSignerAccountId(
                request.signer_account_id.clone(),
            ));
        }
        let receiver_id = Self::parse_receiver_id(&request.receiver_id)?;
        let block_hash = Self::parse_recent_block_hash(&request.recent_block_hash)?;
        let transaction = Transaction::V0(TransactionV0 {
            signer_id,
            public_key: self.signer.public_key(),
            nonce: Self::parse_nonce(&request.nonce)?,
            receiver_id,
            block_hash,
            actions: Self::build_actions(&request.actions)?,
        });
        let payload_hash = Self::payload_hash_hex(&transaction);
        let signature = self.signer.sign(transaction.get_hash_and_size().0.as_ref());
        let signed = SignedTransaction::new(signature, transaction);
        let bytes = to_vec(&signed)
            .map_err(|err| SignerHubError::TransactionSignFailed(err.to_string()))?;
        Ok(SignTransactionResponse {
            payload_hash,
            signed_transaction: encode_base64(&bytes),
        })
    }
}

#[cfg(test)]
mod tests {
    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use near_crypto::SecretKey;

    use super::LocalNearSigner;
    use crate::{
        signer::traits::TransactionSigner,
        types::{
            FunctionCallActionInput, SignTransactionRequest, TransactionAction, TransferActionInput,
        },
    };

    #[test]
    fn derives_nonce_with_offset() {
        assert_eq!(LocalNearSigner::derive_nonce(123, 7), 123_000_007);
    }

    #[test]
    fn signs_transaction_to_base64() {
        let secret_key = SecretKey::from_random(near_crypto::KeyType::ED25519);
        let signer = LocalNearSigner::new("alice.testnet", secret_key).unwrap();
        let response = signer
            .sign_transaction(&SignTransactionRequest {
                signer_account_id: "alice.testnet".to_string(),
                receiver_id: "contract.testnet".to_string(),
                nonce: "42000001".to_string(),
                recent_block_hash: bs58::encode([7u8; 32]).into_string(),
                actions: vec![TransactionAction::FunctionCall(FunctionCallActionInput {
                    method: "ping".to_string(),
                    args_base64: STANDARD.encode(b"{}"),
                    gas: "30000000000000".to_string(),
                    deposit: "0".to_string(),
                })],
            })
            .unwrap();
        assert!(!response.signed_transaction.is_empty());
        assert!(!response.payload_hash.is_empty());
    }

    #[test]
    fn signs_multiple_actions() {
        let secret_key = SecretKey::from_random(near_crypto::KeyType::ED25519);
        let signer = LocalNearSigner::new("alice.testnet", secret_key).unwrap();
        let response = signer
            .sign_transaction(&SignTransactionRequest {
                signer_account_id: "alice.testnet".to_string(),
                receiver_id: "contract.testnet".to_string(),
                nonce: "5".to_string(),
                recent_block_hash: bs58::encode([9u8; 32]).into_string(),
                actions: vec![
                    TransactionAction::Transfer(TransferActionInput {
                        deposit: "1".to_string(),
                    }),
                    TransactionAction::FunctionCall(FunctionCallActionInput {
                        method: "pong".to_string(),
                        args_base64: STANDARD.encode(b"{}"),
                        gas: "1".to_string(),
                        deposit: "0".to_string(),
                    }),
                ],
            })
            .unwrap();
        assert!(!response.signed_transaction.is_empty());
    }
}
