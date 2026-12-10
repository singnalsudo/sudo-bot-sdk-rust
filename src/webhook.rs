use crate::error::{Result, SudoBotError};
use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// Verify `X-Sudo-Bot-Signature: sha256=<hex>` against the raw request body.
pub fn verify_webhook_signature(secret_token: &str, raw_body: &[u8], header_value: Option<&str>) -> bool {
    let Some(header) = header_value.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    if secret_token.is_empty() {
        return false;
    }
    let Ok(mut mac) = HmacSha256::new_from_slice(secret_token.as_bytes()) else {
        return false;
    };
    mac.update(raw_body);
    let expected = format!("sha256={}", hex::encode(mac.finalize().into_bytes()));
    expected == header
}

/// Convenience wrapper that returns a Result for handler code.
pub fn require_webhook_signature(secret_token: &str, raw_body: &[u8], header_value: Option<&str>) -> Result<()> {
    if verify_webhook_signature(secret_token, raw_body, header_value) {
        Ok(())
    } else {
        Err(SudoBotError::Message("invalid webhook signature".into()))
    }
}
