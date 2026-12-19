use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

/// What the owner is approving. Mirrors `approval_kind` in the schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ApprovalKind {
    Allocation,
    Rescue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalClaims {
    pub approval_id: String,
    pub run_id: String,
    pub kind: ApprovalKind,
    /// Unix epoch seconds; the token is useless after this instant.
    pub exp_unix: i64,
    /// One-time-use nonce, checked against `wa:token:{jti}`.
    pub jti: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenError {
    Malformed,
    BadSignature,
    Expired,
}

/// `hex(payload_json).hex(hmac_sha256(secret, payload_json))`.
/// Hex keeps the token dependency-free and copy-safe inside WhatsApp links.
pub fn issue_token(secret: &[u8], claims: &ApprovalClaims) -> Result<String, TokenError> {
    let payload = serde_json::to_vec(claims).map_err(|_| TokenError::Malformed)?;
    let sig = sign(secret, &payload);
    Ok(format!("{}.{}", hex(&payload), hex(&sig)))
}

pub fn verify_token(
    secret: &[u8],
    token: &str,
    now_unix: i64,
) -> Result<ApprovalClaims, TokenError> {
    let (payload_hex, sig_hex) = token.split_once('.').ok_or(TokenError::Malformed)?;
    let payload = unhex(payload_hex).ok_or(TokenError::Malformed)?;
    let sig = unhex(sig_hex).ok_or(TokenError::Malformed)?;

    let mut mac = HmacSha256::new_from_slice(secret).map_err(|_| TokenError::BadSignature)?;
    mac.update(&payload);
    // `verify_slice` is constant time, so a wrong signature leaks no prefix.
    mac.verify_slice(&sig)
        .map_err(|_| TokenError::BadSignature)?;

    let claims: ApprovalClaims =
        serde_json::from_slice(&payload).map_err(|_| TokenError::Malformed)?;
    if claims.exp_unix <= now_unix {
        return Err(TokenError::Expired);
    }
    Ok(claims)
}

/// Value stored in `approvals.token_hash`; the raw token is never persisted.
pub fn token_hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

fn sign(secret: &[u8], payload: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(secret).expect("HMAC accepts any key length");
    mac.update(payload);
    mac.finalize().into_bytes().to_vec()
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(text.len() / 2);
    for pair in text.as_bytes().chunks(2) {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push(((hi << 4) | lo) as u8);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn claims() -> ApprovalClaims {
        ApprovalClaims {
            approval_id: "apr-0012".into(),
            run_id: "run-0012".into(),
            kind: ApprovalKind::Allocation,
            exp_unix: 1_800_000_000,
            jti: "jti-abc".into(),
        }
    }

    #[test]
    fn round_trips_and_hashes_stably() {
        let secret = b"demo-secret";
        let token = issue_token(secret, &claims()).unwrap();
        assert_eq!(
            verify_token(secret, &token, 1_799_999_999).unwrap(),
            claims()
        );
        assert_eq!(token_hash(&token).len(), 64);
        assert_ne!(token_hash(&token), token_hash("other"));
    }

    #[test]
    fn rejects_tampered_payload() {
        let secret = b"demo-secret";
        let token = issue_token(secret, &claims()).unwrap();
        let (payload, sig) = token.split_once('.').unwrap();
        let mut bytes = unhex(payload).unwrap();
        bytes[5] ^= 0x01;
        let tampered = format!("{}.{}", hex(&bytes), sig);
        assert_eq!(
            verify_token(secret, &tampered, 0),
            Err(TokenError::BadSignature)
        );
    }

    #[test]
    fn rejects_wrong_secret_and_expiry() {
        let token = issue_token(b"secret-a", &claims()).unwrap();
        assert_eq!(
            verify_token(b"secret-b", &token, 0),
            Err(TokenError::BadSignature)
        );
        assert_eq!(
            verify_token(b"secret-a", &token, 1_800_000_001),
            Err(TokenError::Expired)
        );
    }

    #[test]
    fn rejects_malformed_input() {
        assert_eq!(verify_token(b"s", "no-dot", 0), Err(TokenError::Malformed));
        assert_eq!(verify_token(b"s", "zz.zz", 0), Err(TokenError::Malformed));
    }
}
