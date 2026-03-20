use base64::{Engine as _, engine::general_purpose::STANDARD};

pub fn encode_base64(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}
