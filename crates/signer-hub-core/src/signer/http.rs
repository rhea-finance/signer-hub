use std::time::Duration;

use reqwest::{
    Client as AsyncClient,
    blocking::Client as BlockingClient,
    header::{CONTENT_TYPE, HeaderMap, HeaderValue},
};
use serde::{Deserialize, Serialize};

use crate::{
    error::SignerHubError,
    signer::traits::TransactionSigner,
    types::{HttpSignerConfig, SignTransactionRequest, SignTransactionResponse, TransactionAction},
};

#[derive(Debug, Clone)]
pub struct HttpSigner {
    config: HttpSignerConfig,
    async_client: AsyncClient,
}

#[derive(Debug, Serialize)]
struct JsonRpcRequest<'a> {
    jsonrpc: &'static str,
    id: &'static str,
    method: &'static str,
    params: &'a SignTransactionRequest,
}

#[derive(Debug, Deserialize)]
struct JsonRpcSuccessResponse {
    result: SignTransactionResponse,
}

#[derive(Debug, Deserialize)]
struct JsonRpcErrorBody {
    code: i64,
    message: String,
    #[serde(default)]
    data: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
struct JsonRpcErrorResponse {
    error: JsonRpcErrorBody,
}

impl HttpSigner {
    pub fn new(config: HttpSignerConfig) -> Self {
        let async_client = AsyncClient::builder()
            .timeout(Duration::from_millis(config.timeout_ms))
            .build()
            .expect("failed to build async HTTP client");
        Self {
            config,
            async_client,
        }
    }

    pub fn url(&self) -> &str {
        &self.config.url
    }

    pub fn api_key(&self) -> &str {
        &self.config.api_key
    }

    fn jsonrpc_url(&self) -> String {
        format!("{}/jsonrpc", self.config.url.trim_end_matches('/'))
    }

    fn validate_request(request: &SignTransactionRequest) -> Result<(), SignerHubError> {
        if request.actions.len() != 1 {
            return Err(SignerHubError::HttpSignerActionRestriction);
        }
        match &request.actions[0] {
            TransactionAction::FunctionCall(_) => Ok(()),
            _ => Err(SignerHubError::HttpSignerActionRestriction),
        }
    }

    fn build_headers(&self) -> Result<HeaderMap, SignerHubError> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        let value = HeaderValue::from_str(self.api_key()).map_err(|err| {
            SignerHubError::HttpSignerRequestFailed(format!("invalid API key header: {err}"))
        })?;
        headers.insert("X-API-Key", value);
        Ok(headers)
    }

    fn build_blocking_client(&self) -> Result<BlockingClient, SignerHubError> {
        BlockingClient::builder()
            .timeout(Duration::from_millis(self.config.timeout_ms))
            .build()
            .map_err(|err| SignerHubError::HttpSignerRequestFailed(err.to_string()))
    }

    fn build_body<'a>(&self, request: &'a SignTransactionRequest) -> JsonRpcRequest<'a> {
        JsonRpcRequest {
            jsonrpc: "2.0",
            id: "signer-hub",
            method: "sign_transaction",
            params: request,
        }
    }

    fn parse_response(response_text: &str) -> Result<SignTransactionResponse, SignerHubError> {
        if let Ok(success) = serde_json::from_str::<JsonRpcSuccessResponse>(response_text) {
            return Ok(success.result);
        }
        if let Ok(error) = serde_json::from_str::<JsonRpcErrorResponse>(response_text) {
            let details = if let Some(data) = error.error.data {
                format!(
                    "code={} message={} data={}",
                    error.error.code, error.error.message, data
                )
            } else {
                format!("code={} message={}", error.error.code, error.error.message)
            };
            return Err(SignerHubError::HttpSignerRpcError(details));
        }
        Err(SignerHubError::HttpSignerInvalidResponse(
            response_text.to_string(),
        ))
    }

    pub async fn sign_transaction_async(
        &self,
        request: &SignTransactionRequest,
    ) -> Result<SignTransactionResponse, SignerHubError> {
        Self::validate_request(request)?;
        let headers = self.build_headers()?;
        let body = self.build_body(request);
        let response = self
            .async_client
            .post(self.jsonrpc_url())
            .headers(headers)
            .json(&body)
            .send()
            .await
            .map_err(|err| SignerHubError::HttpSignerRequestFailed(err.to_string()))?;
        let status = response.status();
        let text = response
            .text()
            .await
            .map_err(|err| SignerHubError::HttpSignerRequestFailed(err.to_string()))?;
        if !status.is_success() {
            return Err(SignerHubError::HttpSignerRequestFailed(format!(
                "status={} body={text}",
                status.as_u16()
            )));
        }
        Self::parse_response(&text)
    }
}

impl TransactionSigner for HttpSigner {
    fn sign_transaction(
        &self,
        request: &SignTransactionRequest,
    ) -> Result<SignTransactionResponse, SignerHubError> {
        Self::validate_request(request)?;
        let headers = self.build_headers()?;
        let body = self.build_body(request);
        let response = self
            .build_blocking_client()?
            .post(self.jsonrpc_url())
            .headers(headers)
            .json(&body)
            .send()
            .map_err(|err| SignerHubError::HttpSignerRequestFailed(err.to_string()))?;
        let status = response.status();
        let text = response
            .text()
            .map_err(|err| SignerHubError::HttpSignerRequestFailed(err.to_string()))?;
        if !status.is_success() {
            return Err(SignerHubError::HttpSignerRequestFailed(format!(
                "status={} body={text}",
                status.as_u16()
            )));
        }
        Self::parse_response(&text)
    }
}

#[cfg(test)]
mod tests {
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread,
        time::Duration,
    };

    use base64::{Engine as _, engine::general_purpose::STANDARD};
    use serde_json::json;

    use super::HttpSigner;
    use crate::{
        error::SignerHubError,
        signer::traits::TransactionSigner,
        types::{
            FunctionCallActionInput, HttpSignerConfig, SignTransactionRequest, TransactionAction,
            TransferActionInput,
        },
    };

    fn signer() -> HttpSigner {
        HttpSigner::new(HttpSignerConfig {
            url: "http://127.0.0.1:8080".to_string(),
            api_key: "test-api-key".to_string(),
            timeout_ms: 5_000,
        })
    }

    fn base_request(actions: Vec<TransactionAction>) -> SignTransactionRequest {
        SignTransactionRequest {
            signer_account_id: "alice.testnet".to_string(),
            receiver_id: "contract.testnet".to_string(),
            nonce: "1".to_string(),
            recent_block_hash: bs58::encode([1u8; 32]).into_string(),
            actions,
        }
    }

    fn spawn_delayed_jsonrpc_server(
        delay: Duration,
        body: String,
    ) -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 4096];
            let bytes_read = stream.read(&mut buffer).unwrap();
            let request = String::from_utf8_lossy(&buffer[..bytes_read]);
            assert!(request.starts_with("POST /jsonrpc HTTP/1.1\r\n"));
            assert!(request.contains("\"method\":\"sign_transaction\""));
            thread::sleep(delay);
            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            let _ = stream.write_all(response.as_bytes());
        });
        (format!("http://{addr}"), server)
    }

    fn spawn_jsonrpc_server(body: String) -> (String, thread::JoinHandle<()>) {
        spawn_delayed_jsonrpc_server(Duration::ZERO, body)
    }


    #[test]
    fn rejects_http_signer_config_without_timeout() {
        let err = serde_json::from_value::<HttpSignerConfig>(json!({
            "url": "http://127.0.0.1:8080",
            "api_key": "test-api-key"
        }))
        .unwrap_err();

        assert!(err.to_string().contains("timeout_ms"));
    }

    #[test]
    fn deserializes_http_signer_config_with_timeout() {
        let config: HttpSignerConfig = serde_json::from_value(json!({
            "url": "http://127.0.0.1:8080",
            "api_key": "test-api-key",
            "timeout_ms": 250
        }))
        .unwrap();

        assert_eq!(config.timeout_ms, 250);
    }

    #[test]
    fn rejects_multiple_actions_for_http_backend() {
        let err = signer()
            .sign_transaction(&base_request(vec![
                TransactionAction::FunctionCall(FunctionCallActionInput {
                    method: "ping".to_string(),
                    args_base64: STANDARD.encode(b"{}"),
                    gas: "1".to_string(),
                    deposit: "0".to_string(),
                }),
                TransactionAction::Transfer(TransferActionInput {
                    deposit: "1".to_string(),
                }),
            ]))
            .unwrap_err();
        assert!(matches!(err, SignerHubError::HttpSignerActionRestriction));
    }

    #[test]
    fn rejects_non_function_call_for_http_backend() {
        let err = signer()
            .sign_transaction(&base_request(vec![TransactionAction::Transfer(
                TransferActionInput {
                    deposit: "1".to_string(),
                },
            )]))
            .unwrap_err();
        assert!(matches!(err, SignerHubError::HttpSignerActionRestriction));
    }

    #[test]
    fn parses_success_response() {
        let response = HttpSigner::parse_response(
            &json!({
                "result": {
                    "payload_hash": "abc",
                    "signed_transaction": "def"
                }
            })
            .to_string(),
        )
        .unwrap();
        assert_eq!(response.payload_hash, "abc");
        assert_eq!(response.signed_transaction, "def");
    }

    #[test]
    fn parses_rpc_error_response() {
        let err = HttpSigner::parse_response(
            &json!({
                "error": {
                    "code": -32000,
                    "message": "denied"
                }
            })
            .to_string(),
        )
        .unwrap_err();
        assert!(matches!(err, SignerHubError::HttpSignerRpcError(_)));
    }

    #[tokio::test]
    async fn signs_transaction_async() {
        let body = json!({
            "result": {
                "payload_hash": "abc",
                "signed_transaction": "def"
            }
        })
        .to_string();
        let (url, server) = spawn_jsonrpc_server(body);
        let signer = HttpSigner::new(HttpSignerConfig {
            url,
            api_key: "test-api-key".to_string(),
            timeout_ms: 5_000,
        });

        let response = signer
            .sign_transaction_async(&base_request(vec![TransactionAction::FunctionCall(
                FunctionCallActionInput {
                    method: "ping".to_string(),
                    args_base64: STANDARD.encode(b"{}"),
                    gas: "1".to_string(),
                    deposit: "0".to_string(),
                },
            )]))
            .await
            .unwrap();
        server.join().unwrap();

        assert_eq!(response.payload_hash, "abc");
        assert_eq!(response.signed_transaction, "def");
    }

    #[test]
    fn signs_transaction_with_blocking_timeout() {
        let body = json!({
            "result": {
                "payload_hash": "abc",
                "signed_transaction": "def"
            }
        })
        .to_string();
        let (url, server) = spawn_delayed_jsonrpc_server(Duration::from_millis(50), body);
        let signer = HttpSigner::new(HttpSignerConfig {
            url,
            api_key: "test-api-key".to_string(),
            timeout_ms: 5,
        });

        let err = signer
            .sign_transaction(&base_request(vec![TransactionAction::FunctionCall(
                FunctionCallActionInput {
                    method: "ping".to_string(),
                    args_base64: STANDARD.encode(b"{}"),
                    gas: "1".to_string(),
                    deposit: "0".to_string(),
                },
            )]))
            .unwrap_err();
        server.join().unwrap();

        assert!(matches!(err, SignerHubError::HttpSignerRequestFailed(_)));
    }

    #[tokio::test]
    async fn signs_transaction_async_timeout() {
        let body = json!({
            "result": {
                "payload_hash": "abc",
                "signed_transaction": "def"
            }
        })
        .to_string();
        let (url, server) = spawn_delayed_jsonrpc_server(Duration::from_millis(50), body);
        let signer = HttpSigner::new(HttpSignerConfig {
            url,
            api_key: "test-api-key".to_string(),
            timeout_ms: 5,
        });

        let err = signer
            .sign_transaction_async(&base_request(vec![TransactionAction::FunctionCall(
                FunctionCallActionInput {
                    method: "ping".to_string(),
                    args_base64: STANDARD.encode(b"{}"),
                    gas: "1".to_string(),
                    deposit: "0".to_string(),
                },
            )]))
            .await
            .unwrap_err();
        server.join().unwrap();

        assert!(matches!(err, SignerHubError::HttpSignerRequestFailed(_)));
    }
}
