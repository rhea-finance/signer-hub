use reqwest::{
    Client as AsyncClient,
    blocking::Client as BlockingClient,
    header::{CONTENT_TYPE, HeaderMap, HeaderValue},
};
use serde::{Deserialize, Serialize};

use crate::{
    error::SignerHubError, near::tx_builder::build_final_block_info, types::NearFinalBlockInfo,
};

#[derive(Debug, Serialize)]
struct JsonRpcRequest {
    jsonrpc: &'static str,
    id: &'static str,
    method: &'static str,
    params: BlockParams,
}

#[derive(Debug, Serialize)]
struct BlockParams {
    finality: &'static str,
}

#[derive(Debug, Deserialize)]
struct JsonRpcSuccessResponse {
    result: BlockView,
}

#[derive(Debug, Deserialize)]
struct BlockView {
    header: BlockHeaderView,
}

#[derive(Debug, Deserialize)]
struct BlockHeaderView {
    height: u64,
    hash: String,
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

pub fn fetch_final_block_info(
    node_url: &str,
    api_key: Option<&str>,
) -> Result<NearFinalBlockInfo, SignerHubError> {
    let client = BlockingClient::new();
    let response = client
        .post(rpc_url(node_url))
        .headers(build_headers(api_key)?)
        .json(&JsonRpcRequest {
            jsonrpc: "2.0",
            id: "signer-hub-final-block",
            method: "block",
            params: BlockParams { finality: "final" },
        })
        .send()
        .map_err(|err| SignerHubError::NearRpcRequestFailed(err.to_string()))?;
    let status = response.status();
    let text = response
        .text()
        .map_err(|err| SignerHubError::NearRpcRequestFailed(err.to_string()))?;
    if !status.is_success() {
        return Err(SignerHubError::NearRpcRequestFailed(format!(
            "status={} body={text}",
            status.as_u16()
        )));
    }
    parse_block_response(&text)
}

pub async fn fetch_final_block_info_async(
    node_url: &str,
    api_key: Option<&str>,
) -> Result<NearFinalBlockInfo, SignerHubError> {
    let client = AsyncClient::new();
    let response = client
        .post(rpc_url(node_url))
        .headers(build_headers(api_key)?)
        .json(&JsonRpcRequest {
            jsonrpc: "2.0",
            id: "signer-hub-final-block",
            method: "block",
            params: BlockParams { finality: "final" },
        })
        .send()
        .await
        .map_err(|err| SignerHubError::NearRpcRequestFailed(err.to_string()))?;
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|err| SignerHubError::NearRpcRequestFailed(err.to_string()))?;
    if !status.is_success() {
        return Err(SignerHubError::NearRpcRequestFailed(format!(
            "status={} body={text}",
            status.as_u16()
        )));
    }
    parse_block_response(&text)
}

fn rpc_url(node_url: &str) -> String {
    node_url.trim_end_matches('/').to_string()
}

fn build_headers(api_key: Option<&str>) -> Result<HeaderMap, SignerHubError> {
    let mut headers = HeaderMap::new();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    if let Some(api_key) = api_key {
        let value = HeaderValue::from_str(api_key).map_err(|err| {
            SignerHubError::NearRpcRequestFailed(format!("invalid API key header: {err}"))
        })?;
        headers.insert("X-API-Key", value);
    }
    Ok(headers)
}

fn parse_block_response(response_text: &str) -> Result<NearFinalBlockInfo, SignerHubError> {
    if let Ok(success) = serde_json::from_str::<JsonRpcSuccessResponse>(response_text) {
        return Ok(build_final_block_info(
            success.result.header.height,
            success.result.header.hash,
        ));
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
        return Err(SignerHubError::NearRpcError(details));
    }
    Err(SignerHubError::NearRpcInvalidResponse(
        response_text.to_string(),
    ))
}

#[cfg(test)]
mod tests {
    use std::{
        env,
        io::{Read, Write},
        net::TcpListener,
        thread,
    };

    use serde_json::json;

    use super::{fetch_final_block_info, fetch_final_block_info_async, parse_block_response};

    fn spawn_rpc_server() -> (String, thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut buffer = [0u8; 4096];
            let bytes_read = stream.read(&mut buffer).unwrap();
            let request = String::from_utf8_lossy(&buffer[..bytes_read]);
            assert!(request.starts_with("POST / HTTP/1.1\r\n"));
            assert!(request.contains("\"method\":\"block\""));
            assert!(request.contains("\"finality\":\"final\""));

            let body = json!({
                "jsonrpc": "2.0",
                "id": "signer-hub-final-block",
                "result": {
                    "header": {
                        "height": 123,
                        "hash": "4wBqpZM9xaSheZzJSMawUKKwhdpChKbZ5eu5ky4Vigw"
                    }
                }
            })
            .to_string();
            let response = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
                body.len(),
                body
            );
            stream.write_all(response.as_bytes()).unwrap();
        });
        (format!("http://{addr}"), server)
    }

    #[test]
    fn fetches_final_block_info() {
        let (url, server) = spawn_rpc_server();

        let response = fetch_final_block_info(&url, None).unwrap();
        server.join().unwrap();

        assert_eq!(response.final_block_height, 123);
        assert_eq!(
            response.recent_block_hash,
            "4wBqpZM9xaSheZzJSMawUKKwhdpChKbZ5eu5ky4Vigw"
        );
        assert_eq!(response.nonce, 123_000_000);
    }

    #[tokio::test]
    async fn fetches_final_block_info_async_works() {
        let (url, server) = spawn_rpc_server();

        let response = fetch_final_block_info_async(&url, None).await.unwrap();
        server.join().unwrap();

        assert_eq!(response.final_block_height, 123);
        assert_eq!(
            response.recent_block_hash,
            "4wBqpZM9xaSheZzJSMawUKKwhdpChKbZ5eu5ky4Vigw"
        );
        assert_eq!(response.nonce, 123_000_000);
    }

    #[test]
    #[ignore = "hits a real NEAR RPC endpoint"]
    fn fetches_real_final_block_info() {
        let rpc_url = env::var("SIGNER_HUB_TEST_NEAR_RPC_URL")
            .unwrap_or_else(|_| "https://rpc.testnet.near.org".to_string());
        let response = fetch_final_block_info(&rpc_url, None).unwrap();

        assert!(response.final_block_height > 0);
        assert!(!response.recent_block_hash.is_empty());
        assert_eq!(response.nonce, response.final_block_height * 10u64.pow(6));
    }

    #[test]
    fn parses_success_response() {
        let response = parse_block_response(
            &json!({
                "result": {
                    "header": {
                        "height": 123,
                        "hash": "4wBqpZM9xaSheZzJSMawUKKwhdpChKbZ5eu5ky4Vigw"
                    }
                }
            })
            .to_string(),
        )
        .unwrap();
        assert_eq!(response.final_block_height, 123);
        assert_eq!(
            response.recent_block_hash,
            "4wBqpZM9xaSheZzJSMawUKKwhdpChKbZ5eu5ky4Vigw"
        );
        assert_eq!(response.nonce, 123_000_000);
    }

    #[test]
    fn parses_rpc_error_response() {
        let err = parse_block_response(
            &json!({
                "error": {
                    "code": -32000,
                    "message": "denied"
                }
            })
            .to_string(),
        )
        .unwrap_err();
        assert!(matches!(err, crate::error::SignerHubError::NearRpcError(_)));
    }
}
