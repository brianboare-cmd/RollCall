//! Enrollment Module for RollCall Phase 2.
//!
//! Handles one-time enrollment tokens, device registration with
//! proof-of-possession verification, device listing, revocation,
//! and replacement for attendee mobile devices.
//!
//! ## Security Properties
//!
//!   - Enrollment tokens are cryptographically random and single-use
//!   - Tokens expire after 5 minutes (default)
//!   - Token consumption is atomic (database transaction)
//!   - Proof-of-possession: device must sign enrollment data with its private key
//!   - Enrollment proofs are bound to workstation identity, token, and device public keys
//!   - One active registered mobile device per attendee per workstation (default)
//!   - Never silently replaces an existing active device
//!   - Device revocation records are immutable (tombstone pattern)

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use crate::database::workstation_identity::{
    base64_decode, base64_encode, ENROLLMENT_TOKEN_TTL_SECONDS, WorkstationIdentity,
    WorkstationIdentityPublic,
};
use chrono::{Utc, TimeZone};
use ed25519_dalek::{Verifier, VerifyingKey};
use rand::rngs::OsRng;
use rand::RngCore;
use rusqlite::Connection;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

// ============================================================================
// Enrollment Token Models
// ============================================================================

/// One-time enrollment token for attendee device enrollment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnrollmentToken {
    pub token: String,
    pub attendee_id: String,
    pub workstation_id: String,
    pub expires_at: i64,        // unix timestamp
    pub consumed: bool,
    pub created_at: String,
}

/// Response for enrollment token creation.
#[derive(Debug, Clone, Serialize)]
pub struct EnrollmentTokenResponse {
    pub token: String,
    pub attendee_id: String,
    pub expires_at: String,
    pub ttl_seconds: i64,
    pub qr_content: String,
}

// ============================================================================
// Device Registration Models
// ============================================================================

/// Registered attendee device.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendeeDevice {
    pub device_id: String,
    pub attendee_id: String,
    pub workstation_id: String,
    pub device_public_key: String,   // base64, Ed25519 public key of device
    pub device_name: Option<String>,
    pub registered_at: String,
    pub last_seen_at: Option<String>,
    pub is_active: bool,
    pub revoked_at: Option<String>,
    pub revocation_reason: Option<String>,
}

/// Device registration request (from mobile app).
#[derive(Debug, Clone, Deserialize)]
pub struct DeviceRegistrationRequest {
    pub enrollment_token: String,
    pub device_public_key: String,   // base64 Ed25519 public key
    pub device_name: Option<String>,
    pub proof_signature: String,     // base64 Ed25519 signature over enrollment data
    pub proof_message: String,       // the message that was signed
}

/// Response for device registration.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceRegistrationResponse {
    pub device_id: String,
    pub attendee_id: String,
    pub registered_at: String,
    pub workstation_public_keys: WorkstationIdentityPublic,
}

// ============================================================================
// Enrollment Token Management
// ============================================================================

/// Generate a one-time enrollment token for an attendee.
/// The token is bound to the workstation identity and attendee.
/// The plaintext token is returned once (in the QR content); only its
/// SHA-256 hash is stored in the database.
pub fn generate_enrollment_token(
    conn: &Connection,
    workstation_identity: &WorkstationIdentity,
    attendee_id: String,
) -> Result<EnrollmentTokenResponse, String> {
    // Generate cryptographically random token
    let mut token_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut token_bytes);
    let token = URL_SAFE_NO_PAD.encode(token_bytes);

    // Store only a SHA-256 hash of the token, never the plaintext
    let token_hash = Sha256::digest(&token_bytes);

    let now = Utc::now();
    let expires_at = now.timestamp() + ENROLLMENT_TOKEN_TTL_SECONDS;

    // Store token hash in database
    conn.execute(
        "INSERT INTO enrollment_tokens (
            token_hash, attendee_id, workstation_id, expires_at, consumed, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![
            token_hash.as_slice(),
            attendee_id,
            workstation_identity.workstation_id,
            expires_at,
            0,
            now.to_rfc3339(),
        ],
    ).map_err(|e| format!("Failed to store enrollment token: {}", e))?;

    // Build enrollment QR content
    // Format: rcq:enroll:v1|<token>|<workstation_id>|<workstation_ed25519_pub>
    let enrollment_qr_content = format!(
        "rcq:enroll:v1|{}|{}|{}",
        token,
        workstation_identity.workstation_id,
        base64_encode(workstation_identity.ed25519_public_key.as_bytes())
    );

    Ok(EnrollmentTokenResponse {
        token,
        attendee_id,
        expires_at: Utc.timestamp_opt(expires_at, 0).unwrap().to_rfc3339(),
        ttl_seconds: ENROLLMENT_TOKEN_TTL_SECONDS,
        qr_content: enrollment_qr_content,
    })
}

/// Consume an enrollment token atomically.
/// Returns the token record if valid and not yet consumed.
/// Marks the token as consumed on success.
pub fn consume_enrollment_token(
    conn: &Connection,
    token: &str,
) -> Result<EnrollmentToken, String> {
    let now = Utc::now().timestamp();

    // Hash the provided token to compare with stored hash
    let token_bytes = URL_SAFE_NO_PAD.decode(token)
        .map_err(|e| format!("Invalid token encoding: {}", e))?;
    let token_hash = Sha256::digest(&token_bytes);
    let token_hash_bytes: Vec<u8> = token_hash.to_vec();

    // Check if token exists, is not consumed, and not expired
    let token_record: Option<(Vec<u8>, String, String, i64, i64)> = conn
        .query_row(
            "SELECT token_hash, attendee_id, workstation_id, expires_at, consumed
             FROM enrollment_tokens
             WHERE token_hash = ?1",
            [token_hash_bytes.as_slice()],
            |row| Ok((
                row.get::<_, Vec<u8>>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, i64>(3)?,
                row.get::<_, i64>(4)?,
            )),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    let (_stored_hash, attendee_id, workstation_id, expires_at, consumed) =
        token_record.ok_or_else(|| "Enrollment token not found".to_string())?;

    if consumed == 1 {
        return Err("Enrollment token already consumed".to_string());
    }

    if now > expires_at {
        return Err("Enrollment token expired".to_string());
    }

    // Mark token as consumed (atomic update - check affected row count
    // to prevent concurrent consumption races)
    let affected = conn.execute(
        "UPDATE enrollment_tokens SET consumed = 1 WHERE token_hash = ?1 AND consumed = 0",
        [token_hash_bytes.as_slice()],
    ).map_err(|e| format!("Failed to consume enrollment token: {}", e))?;

    if affected == 0 {
        return Err("Enrollment token already consumed".to_string());
    }

    Ok(EnrollmentToken {
        token: token.to_string(),
        attendee_id,
        workstation_id,
        expires_at,
        consumed: true,
        created_at: String::new(), // Not needed for consumed token
    })
}

/// List all enrollment tokens (for debugging/admin).
pub(crate) fn list_enrollment_tokens(
    conn: &Connection,
) -> Result<Vec<EnrollmentToken>, String> {
    let mut stmt = conn.prepare(
        "SELECT token_hash, attendee_id, workstation_id, expires_at, consumed, created_at
         FROM enrollment_tokens
         ORDER BY created_at DESC",
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map([], |row| {
        Ok(EnrollmentToken {
            token: URL_SAFE_NO_PAD.encode(row.get::<_, Vec<u8>>(0)?),
            attendee_id: row.get(1)?,
            workstation_id: row.get(2)?,
            expires_at: row.get(3)?,
            consumed: row.get::<_, i64>(4)? == 1,
            created_at: row.get(5)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut tokens = Vec::new();
    for row in rows {
        tokens.push(row.map_err(|e| e.to_string())?);
    }
    Ok(tokens)
}

// ============================================================================
// Device Registration
// ============================================================================

/// Register a new attendee device with proof-of-possession verification.
/// The device must prove possession of its private key by signing the
/// enrollment message, which is bound to the workstation and token.
pub fn register_device(
    conn: &Connection,
    workstation_identity: &WorkstationIdentity,
    request: DeviceRegistrationRequest,
) -> Result<DeviceRegistrationResponse, String> {
    // Consume the enrollment token atomically
    let token = consume_enrollment_token(conn, &request.enrollment_token)?;

    // Verify the token is for this workstation
    if token.workstation_id != workstation_identity.workstation_id {
        return Err("Enrollment token belongs to a different workstation".to_string());
    }

    // Verify the token is for the claimed attendee
    // (attendee_id is in the token record)

    // Parse and verify the device public key
    let device_pub_bytes = base64_decode(&request.device_public_key)
        .map_err(|e| format!("Invalid device public key: {}", e))?;
    let device_public_key: VerifyingKey = device_pub_bytes.as_slice()
        .try_into()
        .map_err(|_| "Invalid Ed25519 public key length".to_string())?;

    // Verify proof-of-possession signature
    let proof_sig_bytes = base64_decode(&request.proof_signature)
        .map_err(|e| format!("Invalid proof signature: {}", e))?;
    let proof_signature: ed25519_dalek::Signature = proof_sig_bytes.as_slice()
        .try_into()
        .map_err(|_| "Invalid signature length".to_string())?;

    // Construct the expected verification message
    // Domain separation: "rcq:enroll:proof:v1"
    let proof_message = format!(
        "rcq:enroll:proof:v1|{}|{}|{}|{}",
        request.enrollment_token,
        workstation_identity.workstation_id,
        token.attendee_id,
        request.device_public_key
    );

    // Verify the signature
    if device_public_key.verify(proof_message.as_bytes(), &proof_signature).is_err() {
        return Err("Proof-of-possession signature verification failed".to_string());
    }

    // Check for existing active device for this attendee on this workstation
    let existing_active: Option<String> = conn
        .query_row(
            "SELECT device_id FROM attendee_devices
             WHERE attendee_id = ?1 AND workstation_id = ?2 AND is_active = 1 AND revoked_at IS NULL
             LIMIT 1",
            [&token.attendee_id, &workstation_identity.workstation_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    if existing_active.is_some() {
        return Err(
            "An active device is already registered for this attendee on this workstation. \
             Revoke the existing device before registering a new one."
                .to_string(),
        );
    }

    // Generate device ID
    let device_id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    // Insert device record
    conn.execute(
        "INSERT INTO attendee_devices (
            device_id, attendee_id, workstation_id, device_public_key,
            device_name, registered_at, last_seen_at, is_active, revoked_at, revocation_reason
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        rusqlite::params![
            device_id,
            token.attendee_id,
            workstation_identity.workstation_id,
            request.device_public_key,
            request.device_name,
            now,
            now, // last_seen_at = registered_at initially
            1,   // is_active
            None::<String>,
            None::<String>,
        ],
    ).map_err(|e| format!("Failed to register device: {}", e))?;

    Ok(DeviceRegistrationResponse {
        device_id,
        attendee_id: token.attendee_id,
        registered_at: now,
        workstation_public_keys: WorkstationIdentityPublic {
            workstation_id: workstation_identity.workstation_id.clone(),
            ed25519_public_key: base64_encode(workstation_identity.ed25519_public_key.as_bytes()),
            x25519_public_key: base64_encode(workstation_identity.x25519_public_key.as_bytes()),
            created_at: workstation_identity.created_at.clone(),
            identity_version: 1,
        },
    })
}

/// List all devices for an attendee on this workstation.
pub(crate) fn list_attendee_devices(
    conn: &Connection,
    attendee_id: &str,
    workstation_id: &str,
) -> Result<Vec<AttendeeDevice>, String> {
    let mut stmt = conn.prepare(
        "SELECT device_id, attendee_id, workstation_id, device_public_key,
                device_name, registered_at, last_seen_at, is_active,
                revoked_at, revocation_reason
         FROM attendee_devices
         WHERE attendee_id = ?1 AND workstation_id = ?2
         ORDER BY registered_at DESC",
    ).map_err(|e| e.to_string())?;

    let rows = stmt.query_map([attendee_id, workstation_id], |row| {
        Ok(AttendeeDevice {
            device_id: row.get(0)?,
            attendee_id: row.get(1)?,
            workstation_id: row.get(2)?,
            device_public_key: row.get(3)?,
            device_name: row.get(4)?,
            registered_at: row.get(5)?,
            last_seen_at: row.get(6)?,
            is_active: row.get::<_, i64>(7)? == 1,
            revoked_at: row.get(8)?,
            revocation_reason: row.get(9)?,
        })
    }).map_err(|e| e.to_string())?;

    let mut devices = Vec::new();
    for row in rows {
        devices.push(row.map_err(|e| e.to_string())?);
    }
    Ok(devices)
}

/// Revoke a device. Marks it as inactive with a revocation reason.
/// This is a tombstone - the record is preserved for audit.
pub fn revoke_device(
    conn: &Connection,
    device_id: &str,
    reason: Option<String>,
) -> Result<(), String> {
    let now = Utc::now().to_rfc3339();

    let updated = conn.execute(
        "UPDATE attendee_devices
         SET is_active = 0, revoked_at = ?1, revocation_reason = ?2
         WHERE device_id = ?3 AND is_active = 1",
        [now, reason.unwrap_or_default(), device_id.to_string()],
    ).map_err(|e| format!("Failed to revoke device: {}", e))?;

    if updated == 0 {
        return Err("Device not found or already revoked".to_string());
    }

    Ok(())
}

/// Replace an active device with a new one.
/// The old device is revoked and the new one is registered atomically.
pub fn replace_device(
    conn: &mut Connection,
    workstation_identity: &WorkstationIdentity,
    old_device_id: &str,
    request: DeviceRegistrationRequest,
) -> Result<DeviceRegistrationResponse, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    // Revoke the old device
    revoke_device(&tx, old_device_id, Some("Device replaced by new enrollment".to_string()))?;

    // Register the new device
    let result = register_device(&tx, workstation_identity, request)?;

    tx.commit().map_err(|e| e.to_string())?;

    Ok(result)
}

// ============================================================================
// Device Management Queries
// ============================================================================

/// Get device by ID (for verification).
pub(crate) fn get_device_by_id(
    conn: &Connection,
    device_id: &str,
) -> Result<Option<AttendeeDevice>, String> {
    let result: Option<(String, String, String, String, Option<String>, String, Option<String>, i64, Option<String>, Option<String>)> = conn
        .query_row(
            "SELECT device_id, attendee_id, workstation_id, device_public_key,
                    device_name, registered_at, last_seen_at, is_active,
                    revoked_at, revocation_reason
             FROM attendee_devices
             WHERE device_id = ?1",
            [device_id],
            |row| Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
                row.get(7)?,
                row.get(8)?,
                row.get(9)?,
            )),
        )
        .optional()
        .map_err(|e| e.to_string())?;

    Ok(result.map(|(did, aid, wid, dpk, dname, reg, lseen, active, revoked, reason)| {
        AttendeeDevice {
            device_id: did,
            attendee_id: aid,
            workstation_id: wid,
            device_public_key: dpk,
            device_name: dname,
            registered_at: reg,
            last_seen_at: lseen,
            is_active: active == 1,
            revoked_at: revoked,
            revocation_reason: reason,
        }
    }))
}

/// Update device last_seen timestamp.
pub(crate) fn update_device_last_seen(
    conn: &Connection,
    device_id: &str,
) -> Result<(), String> {
    let now = Utc::now().to_rfc3339();
    conn.execute(
        "UPDATE attendee_devices SET last_seen_at = ?1 WHERE device_id = ?2",
        [now, device_id.to_string()],
    ).map_err(|e| e.to_string())?;
    Ok(())
}
