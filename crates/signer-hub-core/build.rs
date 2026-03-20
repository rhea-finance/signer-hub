use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=SIGNER_HUB_STARTUP_CIPHERTEXT_B64");
    println!("cargo:rerun-if-env-changed=SIGNER_HUB_STARTUP_CIPHERTEXT_FILE");

    let startup_ciphertext_b64 = env::var("SIGNER_HUB_STARTUP_CIPHERTEXT_B64")
        .ok()
        .or_else(|| {
            env::var("SIGNER_HUB_STARTUP_CIPHERTEXT_FILE")
                .ok()
                .and_then(|path| {
                    println!("cargo:rerun-if-changed={path}");
                    fs::read_to_string(path).ok()
                })
        })
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "__MISSING_STARTUP_CIPHERTEXT_B64__".to_string());

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR is set by cargo"));
    let dest_path = out_dir.join("embedded_startup.rs");

    let generated =
        format!("const EMBEDDED_STARTUP_CIPHERTEXT_B64: &str = {startup_ciphertext_b64:?};\n");

    fs::write(dest_path, generated).expect("write embedded startup config");
}
