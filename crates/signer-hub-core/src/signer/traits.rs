use crate::{
    error::SignerHubError,
    types::{SignTransactionRequest, SignTransactionResponse},
};

pub trait TransactionSigner {
    fn sign_transaction(
        &self,
        request: &SignTransactionRequest,
    ) -> Result<SignTransactionResponse, SignerHubError>;
}
