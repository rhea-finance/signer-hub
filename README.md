# signer-hub

## Build-time embedding example

A standalone example showing how to compile `startup_ciphertext_b64` into a binary is available at [examples/build-embedded-signer/](examples/build-embedded-signer/).

Build it with an embedded startup ciphertext:

```bash
SIGNER_HUB_STARTUP_CIPHERTEXT_B64="..." cargo build -p build-embedded-signer
```

Or load the ciphertext from a file:

```bash
SIGNER_HUB_STARTUP_CIPHERTEXT_FILE=/absolute/path/to/startup_ciphertext.txt cargo build -p build-embedded-signer
```

Then run the already-built binary directly:

```bash
./target/debug/build-embedded-signer
```

The built binary path is:

```text
target/debug/build-embedded-signer
```

If you prefer `cargo run`, pass the same build-time variable again because `cargo run` may rebuild the package and rerun `build.rs`:

```bash
SIGNER_HUB_STARTUP_CIPHERTEXT_FILE=/absolute/path/to/startup_ciphertext.txt cargo run -p build-embedded-signer
```

`signer-hub-core` now has its own `build.rs`. When another Cargo project depends on `signer-hub-core`, Cargo will also run that crate's `build.rs` during the dependency build.

The example uses `initialize_with_embedded_startup(...)`. If `InitConfig.startup_ciphertext_b64` is blank, the library loads the build-time embedded value automatically. If neither a runtime value nor an embedded value exists, initialization returns `MissingEmbeddedStartupCiphertext`.

When the example is initialized without `encrypted_private_key_b64`, it enters `Http` mode and can walk you through building an HTTP-style `sign_transaction` request using the unified request schema. The HTTP backend sends a real JSON-RPC request to `{url}/jsonrpc`, and `http_signer.api_key` is required.

## Rust library example

A runnable Rust example is available at [crates/signer-hub-core/examples/rust-library-usage.rs](crates/signer-hub-core/examples/rust-library-usage.rs).

Run it with:

```bash
cargo run -p signer-hub-core --example rust-library-usage
```

## signer-hub-cli usage

Build the CLI:

```bash
cargo build -p signer-hub-cli
```

Or run it directly:

```bash
cargo run -p signer-hub-cli -- <command>
```

Available commands:

- `encrypt-startup`
- `encrypt-private-key`
- `gen-pass`
- `init-check`
- `sign`

### 1. Generate startup ciphertext

```bash
cargo run -p signer-hub-cli -- encrypt-startup
```

Interactive flow:
- choose manual password input or random password generation
- receive `startup_ciphertext_b64`

### 2. Encrypt a NEAR private key

```bash
cargo run -p signer-hub-cli -- encrypt-private-key
```

Interactive flow:
- enter the NEAR private key plaintext
- enter the password used to protect the private key
- receive `encrypted_private_key_b64`

### 3. Generate a random password only

```bash
cargo run -p signer-hub-cli -- gen-pass
```

### 4. Check whether initialization succeeds

```bash
cargo run -p signer-hub-cli -- init-check
```

Inputs:
- `startup_ciphertext_b64`
- `encrypted_private_key_b64`
- `signer_account_id`
- startup password

Output:
- `Initialized successfully: LocalKey` means the startup password is valid and the encrypted private key was decrypted successfully.

Notes:
- `init-check` currently constructs the `LocalKey` backend only.
- If `encrypted_private_key_b64` is left blank, the command returns an error instead of switching to HTTP mode.

### 5. Sign a transaction locally

```bash
cargo run -p signer-hub-cli -- sign
```

Inputs:
- `startup_ciphertext_b64`
- `encrypted_private_key_b64`
- `signer_account_id`
- `receiver_id`
- `nonce` (decimal string)
- `recent_block_hash` (base58)
- `actions_json` (JSON array matching the unified request schema)
- startup password

Example `actions_json` for multiple actions:

```json
[
  {
    "type": "Transfer",
    "deposit": "1"
  },
  {
    "type": "FunctionCall",
    "method": "ping",
    "args_base64": "e30=",
    "gas": "30000000000000",
    "deposit": "0"
  }
]
```

Output:

```text
payload_hash: ...
signed_transaction: ...
```

## InitConfig shape

The initialization config uses an explicit backend enum:

```rust
InitConfig {
  startup_ciphertext_b64: String,
  signer_backend: SignerBackendConfig,
}
```

Where `SignerBackendConfig` is one of:

```rust
SignerBackendConfig::LocalKey {
  signer_account_id: String,
  encrypted_private_key_b64: String,
}

SignerBackendConfig::Http {
  signer_account_id: String,
  http_signer: HttpSignerConfig {
    url: String,
    api_key: String,
    timeout_ms: u64,
  },
}
```

## Unified signing request

The canonical public signing request uses the same shape for both local and HTTP backends:

```json
{
  "signer_account_id": "alice.testnet",
  "receiver_id": "contract.testnet",
  "nonce": "1000000000",
  "recent_block_hash": "base58-hash",
  "actions": [
    {
      "type": "FunctionCall",
      "method": "ping",
      "args_base64": "e30=",
      "gas": "30000000000000",
      "deposit": "0"
    }
  ]
}
```

## Backend capability rules

- The library interface supports multiple actions.
- The local signer supports multiple actions implemented by the library.
- The current HTTP signer backend requires exactly one `FunctionCall` action and sends a real JSON-RPC request to `{url}/jsonrpc`.
- `http_signer.api_key` is required when using the HTTP backend.
- `http_signer.timeout_ms` is required and sets the total HTTP request timeout in milliseconds.
- `signed_transaction` is the base64-encoded signed NEAR transaction bytes.
- `payload_hash` is the lowercase hex transaction payload hash.

## Final block helper

The crate can also fetch final block metadata for you:

```rust
use signer_hub_core::fetch_final_block_info;

let info = fetch_final_block_info("https://rpc.testnet.near.org", None)?;
println!("height={}", info.final_block_height);
println!("recent_block_hash={}", info.recent_block_hash);
println!("nonce={}", info.nonce);
```

`info.nonce` uses the default rule:

```text
final_block_height * 10^6
```

## Nonce helper

If you want to keep the offset-based Burrow-style rule, use the helper exported by the library:

```text
derive_nonce(final_block_height, nonce_offset)
```

That helper returns the numeric nonce. Convert it to a decimal string before filling `SignTransactionRequest.nonce`.
