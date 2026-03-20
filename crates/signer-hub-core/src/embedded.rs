include!(concat!(env!("OUT_DIR"), "/embedded_startup.rs"));

pub fn embedded_startup_ciphertext_b64() -> Option<&'static str> {
    if EMBEDDED_STARTUP_CIPHERTEXT_B64 == "__MISSING_STARTUP_CIPHERTEXT_B64__" {
        None
    } else {
        Some(EMBEDDED_STARTUP_CIPHERTEXT_B64)
    }
}
