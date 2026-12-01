//! QR Challenge Module for RollCall Phase 1.
//!
//! Generates cryptographically secure, time-limited QR challenges for
//! in-progress attendance sessions. Challenges are authenticated using
//! HMAC-SHA256 with a backend-stored secret key.
//!
//! ## Protocol Format (rcq:v1)
//!
//! The QR code contains a JSON object with the following fields:
//!   - v:    protocol version (integer, 1)
//!   - sid:  session identifier (string)
//!   - cid:  challenge identifier (UUID v4 string)
//!   - iat:  issued at (unix timestamp, seconds)
//!   - exp:  expires at (unix timestamp, seconds = iat + 50)
//!   - sig:  HMAC-SHA256 signature (base64url, no padding)
//!
//! The signature is computed over the canonical JSON payload *without*
//! the `sig` field, using the backend's HMAC secret key.
//!
//! ## Security Properties
//!   - Challenges are unpredictable (cryptographically random nonce).
//!   - Challenges are time-limited (50 second validity).
//!   - Challenges are tamper-evident (HMAC-SHA256 authentication).
//!   - Secret key never leaves the backend.
//!   - No attendee PII or private keys are embedded in the payload.

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use crate::database::connection::open_db;
use crate::database::dpapi_helper::{dpapi_decrypt, dpapi_encrypt};
use chrono::{Utc, TimeZone};
use hmac::{Hmac, Mac};
use rand::rngs::OsRng;
use rand::RngCore;
use rusqlite::Connection;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use std::collections::HashMap;
use std::fs;
use tauri::AppHandle;
use tauri::Manager;
use zeroize::Zeroize;

type HmacSha256 = Hmac<Sha256>;

/// Protocol version identifier embedded in every challenge payload.
pub const QR_PROTOCOL_VERSION: u8 = 1;
/// Protocol prefix used in QR content strings.
pub const QR_PROTOCOL_PREFIX: &str = "rcq:v1";
/// Challenge validity window in seconds.
pub const QR_CHALLENGE_TTL_SECONDS: i64 = 50;

/// Filename for the persisted HMAC secret key.
const QR_SECRET_KEY_FILENAME: &str = "qr_hmac_secret.key";
/// Number of bytes for the HMAC secret key.
const QR_SECRET_KEY_LEN: usize = 32;

/// Canonical challenge payload (without signature).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QrChallengePayload {
    pub v: u8,
    pub sid: String,
    pub cid: String,
    pub iat: i64,
    pub exp: i64,
}

/// Full challenge with signature, suitable for QR code content.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QrChallenge {
    pub v: u8,
    pub sid: String,
    pub cid: String,
    pub iat: i64,
    pub exp: i64,
    pub sig: String,
}

/// Response containing the current valid QR challenge and metadata.
#[derive(Debug, Clone, Serialize)]
pub struct QrChallengeResponse {
    pub challenge_id: String,
    pub session_id: String,
    pub payload: QrChallenge,
    pub qr_content: String,
    pub issued_at: String,
    pub expires_at: String,
    pub ttl_seconds: i64,
}

/// Response containing challenge expiry information.
#[derive(Debug, Clone, Serialize)]
pub struct QrChallengeExpiryResponse {
    pub session_id: String,
    pub challenge_id: Option<String>,
    pub issued_at: Option<String>,
    pub expires_at: Option<String>,
    pub ttl_seconds: i64,
    pub seconds_remaining: i64,
    pub is_expired: bool,
    pub is_active: bool,
}

/// Response for challenge invalidation.
#[derive(Debug, Clone, Serialize)]
pub struct QrChallengeInvalidationResponse {
    pub session_id: String,
    pub invalidated_count: usize,
}

/// Load or generate the HMAC secret key.
/// The key is protected using Windows DPAPI and persisted to the
/// application local data directory so it survives restarts.
pub(crate) fn load_or_create_secret_key(app_handle: &AppHandle) -> Result<Vec<u8>, String> {
    let dir = app_handle
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create app data dir: {}", e))?;
    let key_path = dir.join(QR_SECRET_KEY_FILENAME);

    if key_path.exists() {
        let encrypted = fs::read(&key_path).map_err(|e| format!("Failed to read secret key: {}", e))?;
        decrypt_secret_key(&encrypted)
    } else {
        let mut key = vec![0u8; QR_SECRET_KEY_LEN];
        OsRng.fill_bytes(&mut key);
        let encrypted = encrypt_secret_key(&key)?;
        key.zeroize();
        fs::write(&key_path, &encrypted).map_err(|e| format!("Failed to write secret key: {}", e))?;
        // Re-read to return
        let encrypted = fs::read(&key_path).map_err(|e| format!("Failed to read secret key: {}", e))?;
        decrypt_secret_key(&encrypted)
    }
}

/// Encrypt the HMAC secret key using Windows DPAPI.
fn encrypt_secret_key(key: &[u8]) -> Result<Vec<u8>, String> {
    dpapi_encrypt(key)
}

/// Decrypt the HMAC secret key using Windows DPAPI.
fn decrypt_secret_key(encrypted: &[u8]) -> Result<Vec<u8>, String> {
    dpapi_decrypt(encrypted)
}

/// Compute HMAC-SHA256 signature over the given payload bytes.
pub(crate) fn sign_payload(secret_key: &[u8], payload: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret_key)
        .expect("HMAC key length is valid");
    mac.update(payload);
    let result = mac.finalize();
    URL_SAFE_NO_PAD.encode(result.into_bytes())
}

/// Verify HMAC-SHA256 signature.
pub(crate) fn verify_payload(secret_key: &[u8], payload: &[u8], signature: &str) -> bool {
    let mut mac = HmacSha256::new_from_slice(secret_key)
        .expect("HMAC key length is valid");
    mac.update(payload);
    let sig_bytes = URL_SAFE_NO_PAD.decode(signature).unwrap_or_default();
    mac.verify_slice(&sig_bytes).is_ok()
}

/// Serialize the payload to canonical JSON (no whitespace, sorted keys).
/// We use serde_json with a stable serialization.
pub(crate) fn canonical_payload_json(payload: &QrChallengePayload) -> String {
    // Build a map and serialize to ensure deterministic key ordering.
    let mut map: HashMap<&str, serde_json::Value> = HashMap::new();
    map.insert("v", serde_json::to_value(payload.v).unwrap());
    map.insert("sid", serde_json::to_value(&payload.sid).unwrap());
    map.insert("cid", serde_json::to_value(&payload.cid).unwrap());
    map.insert("iat", serde_json::to_value(payload.iat).unwrap());
    map.insert("exp", serde_json::to_value(payload.exp).unwrap());

    // serde_json::to_string on a Map sorts keys alphabetically by default
    // (BTreeMap behavior). Use BTreeMap for guaranteed ordering.
    let mut btree: std::collections::BTreeMap<&str, serde_json::Value> = std::collections::BTreeMap::new();
    btree.insert("cid", serde_json::to_value(&payload.cid).unwrap());
    btree.insert("exp", serde_json::to_value(payload.exp).unwrap());
    btree.insert("iat", serde_json::to_value(payload.iat).unwrap());
    btree.insert("sid", serde_json::to_value(&payload.sid).unwrap());
    btree.insert("v", serde_json::to_value(payload.v).unwrap());

    serde_json::to_string(&btree).unwrap()
}

/// Generate a QR challenge with a provided secret key (testable without AppHandle).
/// This is the core challenge generation logic used by `generate_challenge`.
pub fn generate_challenge_with_key(
    secret_key: &[u8],
    session_id: &str,
) -> Result<QrChallengeResponse, String> {
    let now = Utc::now();
    let issued_at = now.timestamp();
    let expires_at = issued_at + QR_CHALLENGE_TTL_SECONDS;

    // Generate cryptographically random challenge ID.
    let mut cid_bytes = [0u8; 16];
    OsRng.fill_bytes(&mut cid_bytes);
    let challenge_id = uuid::Uuid::from_bytes(cid_bytes).to_string();

    let payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.clone(),
        iat: issued_at,
        exp: expires_at,
    };

    let canonical = canonical_payload_json(&payload);
    let sig = sign_payload(secret_key, canonical.as_bytes());

    let qr_challenge = QrChallenge {
        v: payload.v,
        sid: payload.sid.clone(),
        cid: payload.cid.clone(),
        iat: payload.iat,
        exp: payload.exp,
        sig: sig.clone(),
    };

    let qr_content = format!(
        "{}|{}|{}",
        QR_PROTOCOL_PREFIX,
        URL_SAFE_NO_PAD.encode(serde_json::to_string(&qr_challenge).unwrap().as_bytes()),
        sig
    );

    Ok(QrChallengeResponse {
        challenge_id,
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content,
        issued_at: now.to_rfc3339(),
        expires_at: Utc.timestamp_opt(expires_at, 0).unwrap().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    })
}

/// Generate a new QR challenge for the given session using the app's persisted secret key.
pub fn generate_challenge(
    app_handle: &AppHandle,
    session_id: &str,
) -> Result<QrChallengeResponse, String> {
    let secret_key = load_or_create_secret_key(app_handle)?;
    generate_challenge_with_key(&secret_key, session_id)
}

/// Store a challenge in the database and mark any existing active
/// challenges for this session as inactive.
pub fn store_challenge(
    conn: &Connection,
    session_id: &str,
    response: &QrChallengeResponse,
) -> Result<(), String> {
    // Deactivate existing active challenges for this session.
    conn.execute(
        "UPDATE session_qr_challenges SET is_active = 0 WHERE session_id = ?1 AND is_active = 1",
        [session_id],
    )
    .map_err(|e| format!("Failed to deactivate existing challenges: {}", e))?;

    conn.execute(
        "INSERT INTO session_qr_challenges (
            id, session_id, challenge_id, payload, signature,
            issued_at, expires_at, is_active
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        rusqlite::params![
            response.challenge_id,
            session_id,
            response.challenge_id,
            serde_json::to_string(&response.payload).unwrap(),
            response.payload.sig,
            response.issued_at,
            response.expires_at,
            1
        ],
    )
    .map_err(|e| format!("Failed to store challenge: {}", e))?;

    Ok(())
}

/// Get the currently active (non-expired) challenge for a session.
/// If no active challenge exists or the current one is expired,
/// generates a new one (only if session is In Progress).
pub fn get_or_create_active_challenge(
    app_handle: &AppHandle,
    session_id: &str,
) -> Result<QrChallengeResponse, String> {
    let conn = open_db(app_handle).map_err(|e| e.to_string())?;

    let now = Utc::now().to_rfc3339();

    // Look for an active, non-expired challenge.
    let existing: Option<(String, String, String, String, String)> = conn
        .prepare(
            "SELECT challenge_id, payload, signature, issued_at, expires_at
             FROM session_qr_challenges
             WHERE session_id = ?1 AND is_active = 1 AND expires_at > ?2
             ORDER BY issued_at DESC LIMIT 1",
        )
        .map_err(|e| e.to_string())?
        .query_row([session_id, &now], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .optional()
        .map_err(|e| e.to_string())?;

    if let Some((cid, payload_json, sig, issued_at, expires_at)) = existing {
        let payload: QrChallenge = serde_json::from_str(&payload_json)
            .map_err(|e| format!("Failed to parse challenge payload: {}", e))?;
        return Ok(QrChallengeResponse {
            challenge_id: cid,
            session_id: session_id.to_string(),
            payload,
            qr_content: format!(
                "{}|{}|{}",
                QR_PROTOCOL_PREFIX,
                URL_SAFE_NO_PAD.encode(payload_json.as_bytes()),
                sig
            ),
            issued_at,
            expires_at,
            ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
        });
    }

    // No valid challenge exists; generate a new one.
    let response = generate_challenge(app_handle, session_id)?;
    store_challenge(&conn, session_id, &response)?;
    Ok(response)
}

/// Get challenge expiry information without generating a new one.
pub fn get_challenge_expiry(
    app_handle: &AppHandle,
    session_id: &str,
) -> Result<QrChallengeExpiryResponse, String> {
    let conn = open_db(app_handle).map_err(|e| e.to_string())?;
    let now = Utc::now();
    let now_rfc3339 = now.to_rfc3339();
    let now_ts = now.timestamp();

    let row: Option<(String, String, String, i64)> = conn
        .prepare(
            "SELECT challenge_id, issued_at, expires_at,
                    (strftime('%s', expires_at) - strftime('%s', ?1)) as seconds_remaining
             FROM session_qr_challenges
             WHERE session_id = ?1 AND is_active = 1
             ORDER BY issued_at DESC LIMIT 1",
        )
        .map_err(|e| e.to_string())?
        .query_row([&now_rfc3339, session_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
            ))
        })
        .optional()
        .map_err(|e| e.to_string())?;

    match row {
        Some((challenge_id, issued_at, expires_at, seconds_remaining)) => {
            let is_expired = now_ts > expires_at.parse::<i64>().unwrap_or(0);
            Ok(QrChallengeExpiryResponse {
                session_id: session_id.to_string(),
                challenge_id: Some(challenge_id),
                issued_at: Some(issued_at),
                expires_at: Some(expires_at),
                ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
                seconds_remaining: if seconds_remaining < 0 { 0 } else { seconds_remaining },
                is_expired,
                is_active: !is_expired,
            })
        }
        None => Ok(QrChallengeExpiryResponse {
            session_id: session_id.to_string(),
            challenge_id: None,
            issued_at: None,
            expires_at: None,
            ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
            seconds_remaining: 0,
            is_expired: true,
            is_active: false,
        }),
    }
}

/// Invalidate all active challenges for a session.
pub fn invalidate_challenges_for_session(
    conn: &Connection,
    session_id: &str,
) -> Result<QrChallengeInvalidationResponse, String> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM session_qr_challenges WHERE session_id = ?1 AND is_active = 1",
        [session_id],
        |row| row.get(0),
    )
    .map_err(|e| e.to_string())?;

    conn.execute(
        "UPDATE session_qr_challenges SET is_active = 0 WHERE session_id = ?1 AND is_active = 1",
        [session_id],
    )
    .map_err(|e| format!("Failed to invalidate challenges: {}", e))?;

    Ok(QrChallengeInvalidationResponse {
        session_id: session_id.to_string(),
        invalidated_count: count as usize,
    })
}

/// Verify a challenge payload's signature.
/// Used by future verification stages (Phase 2+).
pub fn verify_challenge_signature(
    app_handle: &AppHandle,
    payload_json: &str,
    signature: &str,
) -> Result<bool, String> {
    let secret_key = load_or_create_secret_key(app_handle)?;
    let payload_bytes = payload_json.as_bytes();
    Ok(verify_payload(&secret_key, payload_bytes, signature))
}
