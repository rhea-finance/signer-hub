use anyhow::{Result, anyhow};
use clap::{Parser, Subcommand};
use signer_hub_core::{
    InitConfig, SignTransactionRequest, SignerBackendConfig, SignerMode, TransactionAction,
    encrypt_private_key, encrypt_startup_payload, generate_random_passphrase, initialize,
};
use signer_hub_interaction::{Interaction, TerminalInteraction};

#[derive(Debug, Parser)]
#[command(name = "signer-hub")]
#[command(about = "Interactive signer hub for startup password validation and NEAR signing")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    EncryptStartup,
    EncryptPrivateKey,
    GenPass,
    InitCheck,
    Sign,
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    let mut interaction = TerminalInteraction;
    match cli.command {
        Commands::EncryptStartup => run_encrypt_startup(&mut interaction),
        Commands::EncryptPrivateKey => run_encrypt_private_key(&mut interaction),
        Commands::GenPass => run_gen_pass(),
        Commands::InitCheck => run_init_check(&mut interaction),
        Commands::Sign => run_sign(&mut interaction),
    }
}

fn run_encrypt_startup(interaction: &mut impl Interaction) -> Result<()> {
    let password = choose_password(interaction)?;
    let startup_ciphertext_b64 = encrypt_startup_payload(&password)?;
    println!("startup_ciphertext_b64: {startup_ciphertext_b64}");
    Ok(())
}

fn run_encrypt_private_key(interaction: &mut impl Interaction) -> Result<()> {
    let private_key = interaction.prompt_text("Enter NEAR private key plaintext: ")?;
    let password = interaction.prompt_secret("Enter password used to protect the private key: ")?;
    let encrypted_private_key_b64 = encrypt_private_key(&private_key, &password)?;
    println!("encrypted_private_key_b64: {encrypted_private_key_b64}");
    Ok(())
}

fn run_gen_pass() -> Result<()> {
    println!("{}", generate_random_passphrase());
    Ok(())
}

fn run_init_check(interaction: &mut impl Interaction) -> Result<()> {
    let startup_ciphertext_b64 = interaction.prompt_text("Enter startup_ciphertext_b64: ")?;
    let encrypted_private_key_b64 = interaction
        .prompt_optional_text("Enter encrypted_private_key_b64 (press Enter to skip): ")?;
    let signer_account_id = interaction.prompt_text("Enter signer_account_id: ")?;
    let password = interaction.prompt_secret("Enter startup password: ")?;

    let session = initialize(
        &InitConfig {
            startup_ciphertext_b64,
            signer_backend: SignerBackendConfig::LocalKey {
                signer_account_id: signer_account_id.clone(),
                encrypted_private_key_b64: encrypted_private_key_b64.ok_or_else(|| {
                    anyhow!("The init-check command requires encrypted_private_key_b64")
                })?,
            },
        },
        &password,
    )?;

    match session.mode() {
        SignerMode::LocalKey => println!("Initialized successfully: LocalKey"),
        SignerMode::Http => println!("Initialized successfully: Http"),
    }

    Ok(())
}

fn run_sign(interaction: &mut impl Interaction) -> Result<()> {
    let startup_ciphertext_b64 = interaction.prompt_text("Enter startup_ciphertext_b64: ")?;
    let encrypted_private_key_b64 = interaction
        .prompt_optional_text("Enter encrypted_private_key_b64: ")?
        .ok_or_else(|| anyhow!("The sign command requires encrypted_private_key_b64"))?;
    let signer_account_id = interaction.prompt_text("Enter signer_account_id: ")?;
    let receiver_id = interaction.prompt_text("Enter receiver_id: ")?;
    let nonce = interaction.prompt_text("Enter nonce: ")?;
    let recent_block_hash = interaction.prompt_text("Enter recent_block_hash (base58): ")?;
    let actions_json = interaction.prompt_text("Enter actions_json: ")?;
    let actions: Vec<TransactionAction> =
        serde_json::from_str(&actions_json).map_err(|err| anyhow!(err))?;
    let password = interaction.prompt_secret("Enter startup password: ")?;

    let session = initialize(
        &InitConfig {
            startup_ciphertext_b64,
            signer_backend: SignerBackendConfig::LocalKey {
                signer_account_id: signer_account_id.clone(),
                encrypted_private_key_b64,
            },
        },
        &password,
    )?;

    let response = session.sign_transaction(&SignTransactionRequest {
        signer_account_id: signer_account_id.to_string(),
        receiver_id: receiver_id.to_string(),
        nonce: nonce.to_string(),
        recent_block_hash: recent_block_hash.to_string(),
        actions,
    })?;

    println!("payload_hash: {}", response.payload_hash);
    println!("signed_transaction: {}", response.signed_transaction);
    Ok(())
}

fn choose_password(interaction: &mut impl Interaction) -> Result<String> {
    interaction.choose_password_with(generate_random_passphrase)
}
