use crate::error::{Result, SudoBotError};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

type HmacSha256 = Hmac<Sha256>;

/// Verify Mini App `initData` for a bot token.
pub fn verify_webapp_init_data(bot_token: &str, init_data: &str, max_age_seconds: u64) -> Result<BTreeMap<String, String>> {
    let mut pairs = BTreeMap::new();
    let mut hash = None;
    for part in init_data.split('&') {
        let Some((k, v)) = part.split_once('=') else { continue };
        let decoded = urlencoding::decode(v).unwrap_or_else(|_| v.into()).into_owned();
        if k == "hash" {
            hash = Some(decoded);
        } else {
            pairs.insert(k.to_string(), decoded);
        }
    }
    let received = hash.ok_or_else(|| SudoBotError::Message("missing hash".into()))?;
    let data_check = pairs
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect::<Vec<_>>()
        .join("\n");

    let mut secret_mac =
        HmacSha256::new_from_slice(b"WebAppData").map_err(|e| SudoBotError::Message(e.to_string()))?;
    secret_mac.update(&Sha256::digest(bot_token.as_bytes()));
    let secret_key = secret_mac.finalize().into_bytes();

    let mut mac = HmacSha256::new_from_slice(&secret_key).map_err(|e| SudoBotError::Message(e.to_string()))?;
    mac.update(data_check.as_bytes());
    let expected = hex::encode(mac.finalize().into_bytes());
    if expected != received {
        return Err(SudoBotError::Message("bad signature".into()));
    }

    let auth_date: u64 = pairs
        .get("auth_date")
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    if max_age_seconds > 0 && now.abs_diff(auth_date) > max_age_seconds {
        return Err(SudoBotError::Message("expired".into()));
    }
    Ok(pairs)
}
