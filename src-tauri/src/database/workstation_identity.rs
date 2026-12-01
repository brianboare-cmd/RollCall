//! Workstation Identity Module for RollCall Phase 2.
//!
//! Generates and manages a permanent cryptographic identity for each
//! workstation installation. This identity is used for authenticated
//! registration with the central Amazon API Gateway / Lambda backend and
//! for binding attendance messages to a specific physical workstation.
//! The communication layer is transport-independent and designed to work
//! over AWS API Gateway WebSocket without modification.
//!
//! ## Identity Components
//!
//!   - Workstation UUID: Permanent cryptographically random identifier
//!   - Ed25519 Signing Key: Signs attendance messages and enrollment proofs
//!   - X25519 Encryption Key: Key agreement for encrypted message transport
//!
//! ## Key Storage
//!
//! Private keys are protected using Windows DPAPI and persisted to the
//! application local data directory. Public key material may be shared
//! with the central gateway during registration.
//!
//! ## Security Properties
//!
//!   - Keys generated once on first initialization, never regenerated
//!   - Private keys never exposed through Tauri commands or logs
//!   - Private keys protected at rest via OS-backed encryption (DPAPI)
//!   - Signing and encryption keys kept in separate key pairs
//!   - Corrupted or missing identity detected, never silently replaced

use crate::database::connection::open_db;
use crate::database::dpapi_helper::{dpapi_decrypt, dpapi_encrypt};
use base64::Engine;
use chrono::{Utc, TimeZone};
use ed25519_dalek::{Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use rand::RngCore;
use rusqlite::Connection;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use x25519_dalek::PublicKey as X25519PublicKey;
use zeroize::Zeroize;

// ============================================================================
// Constants
// ============================================================================

/// Identity module version for future migration support.
pub const IDENTITY_MODULE_VERSION: u8 = 1;

/// Default enrollment token expiry in seconds (5 minutes).
pub const ENROLLMENT_TOKEN_TTL_SECONDS: i64 = 300;

/// Filename for the persisted workstation identity file.
const IDENTITY_FILENAME: &str = "workstation_identity.json";

// ============================================================================
// Identity Data Models
// ============================================================================

/// Persisted workstation identity (private key material encrypted at rest).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkstationIdentityRecord {
    pub workstation_id: String,
    pub ed25519_public_key: String,   // base64
    pub x25519_public_key: String,    // base64
    pub ed25519_private_key_encrypted: String, // base64, DPAPI-encrypted on Windows
    pub x25519_private_key_encrypted: String,  // base64, DPAPI-encrypted on Windows
    pub created_at: String,
    pub identity_version: u8,
}

/// Public-facing workstation identity information (safe to expose).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkstationIdentityPublic {
    pub workstation_id: String,
    pub ed25519_public_key: String,   // base64
    pub x25519_public_key: String,    // base64
    pub created_at: String,
    pub identity_version: u8,
}

/// In-memory workstation identity with access to private keys.
/// Private keys are zeroized on drop.
#[derive(Debug)]
pub struct WorkstationIdentity {
    pub workstation_id: String,
    pub signing_key: SigningKey,
    pub encryption_key: Vec<u8>,
    pub ed25519_public_key: VerifyingKey,
    pub x25519_public_key: X25519PublicKey,
    pub created_at: String,
}

impl Drop for WorkstationIdentity {
    fn drop(&mut self) {
        self.signing_key.to_bytes().zeroize();
        self.encryption_key.zeroize();
    }
}

// ============================================================================
// Identity Management
// ============================================================================

/// Directory for persisted identity files.
fn identity_dir(app_handle: &AppHandle) -> Result<PathBuf, String> {
    let dir = app_handle
        .path()
        .app_local_data_dir()
        .map_err(|e| format!("Failed to get app data dir: {}", e))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create app data dir: {}", e))?;
    Ok(dir)
}

fn identity_path(app_handle: &AppHandle) -> Result<PathBuf, String> {
    Ok(identity_dir(app_handle)?.join(IDENTITY_FILENAME))
}

/// Load or create the workstation identity.
/// Returns the existing identity if one exists, otherwise generates a new one.
/// Detects missing or corrupted identity data without silently replacing.
pub fn load_or_create_identity(app_handle: &AppHandle) -> Result<WorkstationIdentityPublic, String> {
    let path = identity_path(app_handle)?;

    if path.exists() {
        // Load existing identity
        let record: WorkstationIdentityRecord = serde_json::from_str(
            &fs::read_to_string(&path).map_err(|e| format!("Failed to read identity file: {}", e))?
        ).map_err(|e| format!("Corrupted identity file: {}", e))?;

        // Validate that we can reconstruct the public keys
        let _ed_pub: VerifyingKey = base64_decode(&record.ed25519_public_key)
            .map_err(|e| format!("Invalid Ed25519 public key in identity: {}", e))?
            .as_slice()
            .try_into()
            .map_err(|_| "Invalid Ed25519 public key length".to_string())?;

        let _x_pub: X25519PublicKey = {
            let bytes: [u8; 32] = base64_decode(&record.x25519_public_key)
                .map_err(|e| format!("Invalid X25519 public key in identity: {}", e))?
                .as_slice()
                .try_into()
                .map_err(|_| "Invalid X25519 public key length".to_string())?;
            X25519PublicKey::from(bytes)
        };

        Ok(WorkstationIdentityPublic {
            workstation_id: record.workstation_id,
            ed25519_public_key: record.ed25519_public_key,
            x25519_public_key: record.x25519_public_key,
            created_at: record.created_at,
            identity_version: record.identity_version,
        })
    } else {
        // Generate new identity
        let identity = generate_new_identity()?;
        save_identity_record(app_handle, &identity)?;
        Ok(WorkstationIdentityPublic {
            workstation_id: identity.workstation_id.clone(),
            ed25519_public_key: base64_encode(identity.ed25519_public_key.as_bytes()),
            x25519_public_key: base64_encode(identity.x25519_public_key.as_bytes()),
            created_at: identity.created_at.clone(),
            identity_version: IDENTITY_MODULE_VERSION,
        })
    }
}

/// Load the full identity (with private keys) for signing operations.
/// Private keys are decrypted from DPAPI-protected storage.
pub fn load_full_identity(app_handle: &AppHandle) -> Result<WorkstationIdentity, String> {
    let path = identity_path(app_handle)?;

    if !path.exists() {
        return Err("Workstation identity not found. Initialize identity first.".to_string());
    }

    let record: WorkstationIdentityRecord = serde_json::from_str(
        &fs::read_to_string(&path).map_err(|e| format!("Failed to read identity file: {}", e))?
    ).map_err(|e| format!("Corrupted identity file: {}", e))?;

    // Decrypt private keys using DPAPI
    let ed_private_bytes = decrypt_private_key(&record.ed25519_private_key_encrypted)?;
    let x_private_bytes = decrypt_private_key(&record.x25519_private_key_encrypted)?;

    let signing_key = SigningKey::from_bytes(
        ed_private_bytes.as_slice().try_into()
        .map_err(|_| "Invalid Ed25519 private key length".to_string())?
    );

    let encryption_key = x_private_bytes;

    let ed25519_public_key: VerifyingKey = base64_decode(&record.ed25519_public_key)
        .map_err(|e| format!("Invalid Ed25519 public key: {}", e))?
        .as_slice()
        .try_into()
        .map_err(|_| "Invalid Ed25519 public key length".to_string())?;

    let x25519_public_key: X25519PublicKey = {
        let bytes: [u8; 32] = base64_decode(&record.x25519_public_key)
            .map_err(|e| format!("Invalid X25519 public key: {}", e))?
            .as_slice()
            .try_into()
            .map_err(|_| "Invalid X25519 public key length".to_string())?;
        X25519PublicKey::from(bytes)
    };

    Ok(WorkstationIdentity {
        workstation_id: record.workstation_id,
        signing_key,
        encryption_key,
        ed25519_public_key,
        x25519_public_key,
        created_at: record.created_at,
    })
}

/// Generate a new cryptographic identity.
fn generate_new_identity() -> Result<WorkstationIdentity, String> {
    let mut rng = OsRng;

    // Generate Ed25519 signing key from random bytes
    let mut signing_seed = [0u8; 32];
    OsRng.fill_bytes(&mut signing_seed);
    let signing_key = SigningKey::from_bytes(&signing_seed);
    let ed25519_public_key = signing_key.verifying_key();

    // Generate X25519 encryption key from random bytes
    let mut encryption_seed = [0u8; 32];
    OsRng.fill_bytes(&mut encryption_seed);
    let encryption_key = encryption_seed.to_vec();
    let x25519_public_key = X25519PublicKey::from(encryption_seed);

    let workstation_id = uuid::Uuid::new_v4().to_string();
    let created_at = Utc::now().to_rfc3339();

    Ok(WorkstationIdentity {
        workstation_id,
        signing_key,
        encryption_key,
        ed25519_public_key,
        x25519_public_key,
        created_at,
    })
}

/// Save identity record to disk with DPAPI-protected private keys.
fn save_identity_record(
    app_handle: &AppHandle,
    identity: &WorkstationIdentity,
) -> Result<(), String> {
    let path = identity_path(app_handle)?;

    let ed_private_encrypted = encrypt_private_key(&identity.signing_key.to_bytes())?;
    let x_private_encrypted = encrypt_private_key(&identity.encryption_key)?;

    let record = WorkstationIdentityRecord {
        workstation_id: identity.workstation_id.clone(),
        ed25519_public_key: base64_encode(&identity.ed25519_public_key.to_bytes()),
        x25519_public_key: base64_encode(&identity.x25519_public_key.as_bytes().to_vec()),
        ed25519_private_key_encrypted: ed_private_encrypted,
        x25519_private_key_encrypted: x_private_encrypted,
        created_at: identity.created_at.clone(),
        identity_version: IDENTITY_MODULE_VERSION,
    };

    let json = serde_json::to_string_pretty(&record)
        .map_err(|e| format!("Failed to serialize identity: {}", e))?;

    fs::write(&path, json).map_err(|e| format!("Failed to write identity file: {}", e))?;

    Ok(())
}

/// Encrypt private key material using DPAPI on Windows.
fn encrypt_private_key(key_bytes: &[u8]) -> Result<String, String> {
    let encrypted = dpapi_encrypt(key_bytes)
        .map_err(|e| format!("DPAPI encryption failed: {}", e))?;
    Ok(base64_encode(&encrypted))
}

/// Decrypt private key material using DPAPI on Windows.
fn decrypt_private_key(encrypted_b64: &str) -> Result<Vec<u8>, String> {
    let encrypted = base64_decode(encrypted_b64)
        .map_err(|e| format!("Invalid base64 in encrypted key: {}", e))?;
    let decrypted = dpapi_decrypt(&encrypted)
        .map_err(|e| format!("DPAPI decryption failed: {}", e))?;
    Ok(decrypted)
}

// ============================================================================
// Base64 Helpers (pub(crate) for use by other modules)
// ============================================================================

pub(crate) fn base64_encode(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

pub(crate) fn base64_decode(input: &str) -> Result<Vec<u8>, String> {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(input)
        .map_err(|e| format!("Base64 decode error: {}", e))
}

// ============================================================================
// Database Persistence for Identity Metadata
// ============================================================================

/// Persist workstation identity metadata to the database.
pub fn persist_identity_metadata(
    conn: &Connection,
    identity: &WorkstationIdentityPublic,
) -> Result<(), String> {
    conn.execute(
        "INSERT OR REPLACE INTO workstation_identities (
            workstation_id, ed25519_public_key, x25519_public_key,
            created_at, identity_version
        ) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            identity.workstation_id,
            identity.ed25519_public_key,
            identity.x25519_public_key,
            identity.created_at,
            identity.identity_version,
        ],
    ).map_err(|e| format!("Failed to persist identity metadata: {}", e))?;

    Ok(())
}

/// Load workstation identity metadata from the database.
pub fn load_identity_metadata(
    conn: &Connection,
) -> Result<Option<WorkstationIdentityPublic>, String> {
    let result: Option<(String, String, String, String, u8)> = conn
        .query_row(
            "SELECT workstation_id, ed25519_public_key, x25519_public_key,
                    created_at, identity_version
             FROM workstation_identities
             LIMIT 1",
            [],
            |row| Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            )),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    Ok(result.map(|(wid, ed_pub, x_pub, created, version)| {
        WorkstationIdentityPublic {
            workstation_id: wid,
            ed25519_public_key: ed_pub,
            x25519_public_key: x_pub,
            created_at: created,
            identity_version: version,
        }
    }))
}