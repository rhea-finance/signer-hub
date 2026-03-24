use anyhow::{Result, anyhow};
use serde_json::json;
use signer_hub_core::{
    FunctionCallActionInput, HttpSignerConfig, InitConfig, SignTransactionRequest,
    SignerBackendConfig, SignerMode, TransactionAction, fetch_final_block_info,
    initialize_with_embedded_startup,
};
use signer_hub_interaction::{Interaction, TerminalInteraction};

fn main() -> Result<()> {
    println!("Embedded startup_ciphertext_b64 is loaded from build-time configuration.");

    let mut interaction = TerminalInteraction;
    let http_signer_url =
        interaction.prompt_optional_text("Enter http_signer_url (press Enter for default): ")?;
    let encrypted_private_key_b64 = interaction
        .prompt_optional_text("Enter encrypted_private_key_b64 (press Enter to skip): ")?;
    let http_signer_timeout_ms: u64 = interaction
        .prompt_text("Enter http_signer_timeout_ms: ")?
        .parse()?;
    let signer_account_id = interaction.prompt_text("Enter signer_account_id: ")?;
    let signer_backend = if let Some(encrypted_private_key_b64) = encrypted_private_key_b64.clone()
    {
        SignerBackendConfig::LocalKey {
            signer_account_id: signer_account_id.clone(),
            encrypted_private_key_b64,
        }
    } else {
        SignerBackendConfig::Http {
            signer_account_id: signer_account_id.clone(),
            http_signer: HttpSignerConfig {
                url: http_signer_url.unwrap_or_else(|| "http://127.0.0.1:8080".to_string()),
                api_key: interaction.prompt_text("Enter http_signer_api_key: ")?,
                timeout_ms: http_signer_timeout_ms,
            },
        }
    };
    let password = interaction.prompt_secret("Enter startup password: ")?;

    let session = initialize_with_embedded_startup(
        &InitConfig {
            startup_ciphertext_b64: String::new(),
            signer_backend,
        },
        &password,
    )?;

    match session.mode() {
        SignerMode::LocalKey => {
            println!("Initialized successfully: LocalKey");
            if interaction
                .confirm("Fetch final block info and sign a demo transaction now? [Y/n]: ")?
            {
                let final_block = fetch_final_block_info("https://rpc.testnet.near.org", None)?;
                println!("final_block_height: {}", final_block.final_block_height);
                println!("recent_block_hash: {}", final_block.recent_block_hash);
                println!("derived_nonce: {}", final_block.nonce);
                let response = session.sign_transaction(&build_function_call_request(
                    signer_account_id,
                    &final_block,
                    &mut interaction,
                )?)?;
                println!("payload_hash: {}", response.payload_hash);
                println!("signed_transaction: {}", response.signed_transaction);
            }
        }
        SignerMode::Http => {
            println!("Initialized successfully: Http");
            println!("This path demonstrates the unified HTTP-style request shape.");
            println!(
                "Configured HTTP signer endpoint: {}",
                session.http_signer_url().unwrap_or("<missing>")
            );
            println!(
                "Configured HTTP signer API key: {}",
                session.http_signer_api_key().unwrap_or("<missing>")
            );
            println!(
                "Configured HTTP signer timeout_ms: {}",
                http_signer_timeout_ms
            );
            if interaction.confirm(
                "Fetch final block info and build an HTTP-style signing request now? [Y/n]: ",
            )? {
                let final_block = fetch_final_block_info("https://rpc.testnet.near.org", None)?;
                println!("final_block_height: {}", final_block.final_block_height);
                println!("recent_block_hash: {}", final_block.recent_block_hash);
                println!("derived_nonce: {}", final_block.nonce);
                let request =
                    build_function_call_request(signer_account_id, &final_block, &mut interaction)?;
                print_http_jsonrpc_example(
                    &request,
                    session.http_signer_url().unwrap_or("<missing>"),
                    session.http_signer_api_key().unwrap_or("<missing>"),
                )?;
                match session.sign_transaction(&request) {
                    Ok(response) => {
                        println!("payload_hash: {}", response.payload_hash);
                        println!("signed_transaction: {}", response.signed_transaction);
                    }
                    Err(err) => {
                        println!("HTTP path result: {err}");
                        println!(
                            "The current backend sent the JSON-RPC request. If this failed, check the URL, API key, and remote signer service."
                        );
                    }
                }
            }
        }
    }

    Ok(())
}

fn build_function_call_request(
    signer_account_id: String,
    final_block: &signer_hub_core::NearFinalBlockInfo,
    interaction: &mut impl Interaction,
) -> Result<SignTransactionRequest> {
    Ok(SignTransactionRequest {
        signer_account_id,
        receiver_id: interaction.prompt_text("Enter receiver_id: ")?,
        nonce: final_block.nonce.to_string(),
        recent_block_hash: final_block.recent_block_hash.clone(),
        actions: vec![TransactionAction::FunctionCall(FunctionCallActionInput {
            method: interaction.prompt_text("Enter method: ")?,
            args_base64: interaction.prompt_text("Enter args_base64: ")?,
            gas: interaction.prompt_text("Enter gas: ")?,
            deposit: interaction.prompt_text("Enter deposit: ")?,
        })],
    })
}

fn print_http_jsonrpc_example(
    request: &SignTransactionRequest,
    http_signer_url: &str,
    http_signer_api_key: &str,
) -> Result<()> {
    let body = json!({
        "jsonrpc": "2.0",
        "id": "example-sign-request",
        "method": "sign_transaction",
        "params": request,
    });
    println!("HTTP signer URL: {http_signer_url}/jsonrpc");
    println!("HTTP signer API key: {}", http_signer_api_key);
    println!("HTTP JSON-RPC request body:");
    println!(
        "{}",
        serde_json::to_string_pretty(&body).map_err(|err| anyhow!(err))?
    );
    Ok(())
}
