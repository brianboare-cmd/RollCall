//! Attendance Verification Module for RollCall Phase 2.
//!
//! Provides reusable Rust verification functions that validate:
//!   - Workstation identity
//!   - Session identity
//!   - QR challenge authenticity and expiry
//!   - Registered attendee device identity
//!   - Ed25519 signature
//!   - Device revocation status
//!   - Frozen session eligibility
//!   - Existing attendance records (duplicate detection)
//!
//! ## Signed Message Encoding (Domain Separation)
//!
//! Version 2 signed attendance messages use the canonical format:
//!   rcq:attend:v2|<workstation_id>|<session_id>|<challenge_id>|<attendee_id>|<device_id>|<timestamp>|<request_id>
//!
//! The <challenge_id> field binds the attendance proof to a specific QR
//! challenge, preventing a signature captured under one challenge from being
//! replayed against a different challenge for the same session/attendee/device.
//! The <request_id> field binds the attendance proof to a specific client
//! request, preventing request ID substitution and replay attacks.
//!
//! For location-enabled check-ins, v3 uses the same fields as v2 followed by
//! |<latitude>|<longitude>|<horizontal_accuracy_meters>. In v3 the signed
//! timestamp is the phone location fix time in Unix seconds.
//!
//! Canonical serialization uses pipe-separated fields with no escaping. Field
//! values containing a pipe character are rejected.
//!
//! ## Security Properties
//!
//!   - Ed25519 signatures (established algorithm, not custom)
//!   - Domain separation prevents cross-protocol attacks
//!   - Workstation binding prevents cross-workstation replay
//!   - Session binding prevents cross-session replay
//!   - Challenge binding prevents cross-challenge replay
//!   - Request ID binding prevents request ID substitution attacks
//!   - Challenge existence and active state verified in persistent storage
//!   - Session status (In Progress) verified in persistent storage
//!   - Device revocation checked
//!   - Frozen eligibility checked (only eligible attendees can check in)
//!   - Duplicate attendance prevented (one check-in per attendee per session)
//!   - Attendance recording verifies and inserts within one transaction

use crate::database::session_location::{LocationRejection, SessionLocation};
use crate::database::qr_challenge::{
    canonical_payload_json, verify_payload, QrChallengePayload, QR_PROTOCOL_VERSION,
};
use crate::database::workstation_identity::base64_decode;
use chrono::Utc;
use ed25519_dalek::{Signature as EdSignature, Verifier, VerifyingKey};
use rusqlite::Connection;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

// Attendance message protocol version. Version 2 adds request_id binding.
pub const ATTENDANCE_MESSAGE_VERSION: u8 = 2;

// ============================================================================
// Verification Models
// ============================================================================

/// Result of attendance message verification.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceVerificationResult {
    pub valid: bool,
    pub workstation_id: String,
    pub session_id: String,
    pub attendee_id: Option<String>,
    pub device_id: Option<String>,
    pub reason: Option<String>,
}

/// Structured result of recording an attendance check-in.
/// Clearly distinguishes between success and each failure mode.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum AttendanceRecordResult {
    /// Attendance was recorded successfully.
    Recorded {
        attendee_id: String,
        device_id: String,
        session_id: String,
        checked_in_at: String,
    },
    /// An attendance record already exists for this attendee and session.
    DuplicateAttendance {
        attendee_id: String,
        session_id: String,
    },
    /// The QR challenge is invalid or has expired.
    InvalidChallenge { reason: String },
    /// The device is not registered or has been revoked.
    InvalidDevice { reason: String },
    /// The attendee is not eligible for this session.
    IneligibleAttendee { attendee_id: String },
    /// The session is not currently In Progress.
    SessionNotInProgress { status: String },
    /// The request ID was already processed (replay attack).
    ReplayedRequest { request_id: String },
    LocationRejected { reason: LocationRejection },
    /// A database error occurred.
    DatabaseError { reason: String },
}

/// Verification context for attendance messages.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceProof {
    pub session_id: String,
    pub challenge_id: String,
    pub challenge_payload: String,
    pub challenge_signature: String,
    pub attendee_message: String,
    pub attendee_signature: String,
    pub attendee_device_public_key: String,
    pub request_id: String,
}

impl AttendanceProof {
    pub fn context<'a>(&'a self, workstation_id: &'a str, hmac_secret: &'a [u8]) -> VerificationContext<'a> {
        VerificationContext {
            workstation_id,
            session_id: &self.session_id,
            challenge_id: &self.challenge_id,
            challenge_payload: &self.challenge_payload,
            challenge_signature: &self.challenge_signature,
            attendee_message: &self.attendee_message,
            attendee_signature: &self.attendee_signature,
            attendee_device_public_key: &self.attendee_device_public_key,
            hmac_secret,
            request_id: &self.request_id,
        }
    }
}

/// Borrowed context with trusted workstation credentials.
pub struct VerificationContext<'a> {
    pub workstation_id: &'a str,
    pub session_id: &'a str,
    pub challenge_id: &'a str,
    pub challenge_payload: &'a str,
    pub challenge_signature: &'a str,
    pub attendee_message: &'a str,
    pub attendee_signature: &'a str,
    pub attendee_device_public_key: &'a str,
    pub hmac_secret: &'a [u8],
    pub request_id: &'a str,
}

/// Registered attendee device (lightweight view for verification).
#[derive(Debug, Clone)]
pub struct DeviceView {
    pub device_id: String,
    pub attendee_id: String,
    pub workstation_id: String,
    pub device_public_key: String,
    pub is_active: bool,
}

// ============================================================================
// Attendance Verification (Full Pipeline)
// ============================================================================

/// Verify a complete attendance check-in message.
///
/// This validates the entire chain of trust:
///   1. QR challenge is authentic (HMAC-SHA256), not expired
///   2. Challenge exists in persistent storage (session_qr_challenges table)
///   3. Challenge has not been invalidated (is_active = 1)
///   4. Challenge belongs to the intended session
///   5. Session is currently In Progress
///   6. Challenge is bound to the correct workstation and session
///   7. Attendee signature binds to the exact challenge ID (challenge binding)
///   8. Attendee signature binds to the exact request ID (request ID binding)
///   9. Attendee device public key is valid
///   10. Attendee device signature is valid (Ed25519 proof-of-possession)
///   11. Attendee device remains registered and active
///   12. Attendee is eligible for the session (frozen eligibility)
///   13. No duplicate attendance record exists
///
/// Verifies an attendance request without inserting a record.
pub fn verify_attendance_message(
    conn: &Connection,
    context: VerificationContext<'_>,
) -> Result<AttendanceVerificationResult, String> {
    let mut result = AttendanceVerificationResult {
        valid: false,
        workstation_id: context.workstation_id.to_string(),
        session_id: context.session_id.to_string(),
        attendee_id: None,
        device_id: None,
        reason: None,
    };

    // Step 1: Verify QR challenge authenticity (HMAC-SHA256)
    let challenge_payload: QrChallengePayload = serde_json::from_str(context.challenge_payload)
        .map_err(|e| format!("Invalid challenge payload JSON: {}", e))?;

    // Verify challenge protocol version
    if challenge_payload.v != QR_PROTOCOL_VERSION {
        result.reason = Some(format!(
            "Unsupported QR protocol version: {}",
            challenge_payload.v
        ));
        return Ok(result);
    }

    // Verify challenge is for this session
    if challenge_payload.sid != context.session_id {
        result.reason = Some(
            "QR challenge session ID does not match target session".to_string(),
        );
        return Ok(result);
    }

    // Verify challenge HMAC signature
    let canonical = canonical_payload_json(&challenge_payload);
    if !verify_payload(context.hmac_secret, canonical.as_bytes(), context.challenge_signature) {
        result.reason = Some("QR challenge signature verification failed".to_string());
        return Ok(result);
    }

    // Check challenge expiry — workstation clock is authoritative
    let now = Utc::now().timestamp();
    if now > challenge_payload.exp {
        result.reason = Some("QR challenge has expired".to_string());
        return Ok(result);
    }

    // Step 1b: Verify challenge exists and is active in persistent storage.
    // This is the authoritative check that prevents use of invalidated,
    // missing, or cross-session challenges.
    let challenge_record: Option<(String, String, i64)> = conn
        .query_row(
            "SELECT challenge_id, session_id, is_active
             FROM session_qr_challenges
             WHERE challenge_id = ?1
             ORDER BY issued_at DESC LIMIT 1",
            [context.challenge_id],
            |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, i64>(2)?)),
        )
        .optional()
        .map_err(|e| format!("Failed to look up challenge in storage: {}", e))?;

    let (stored_challenge_id, stored_session_id, is_active) =
        challenge_record.ok_or_else(|| "QR challenge not found in storage".to_string())?;

    // Challenge must not have been invalidated.
    if is_active != 1 {
        result.reason = Some("QR challenge has been invalidated".to_string());
        return Ok(result);
    }

    // Challenge must belong to the intended session.
    if stored_session_id != context.session_id {
        result.reason = Some(
            "QR challenge belongs to a different session".to_string(),
        );
        return Ok(result);
    }

    // Verify the challenge ID in the message matches the stored challenge.
    if stored_challenge_id != context.challenge_id {
        result.reason = Some(
            "QR challenge ID does not match stored challenge".to_string(),
        );
        return Ok(result);
    }

    // Verify the session is currently In Progress.
    let session_status: Option<String> = conn
        .query_row(
            "SELECT status FROM sessions WHERE id = ?1",
            [context.session_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed to look up session status: {}", e))?;

    let session_status = session_status.ok_or_else(|| {
        "Session not found for QR challenge".to_string()
    })?;

    if session_status != "In Progress" {
        result.reason = Some(format!(
            "Session is not In Progress (current status: {})",
            session_status
        ));
        return Ok(result);
    }

    // Verify that the attendance message references this exact challenge
    if context.challenge_id != challenge_payload.cid {
        result.reason = Some(
            "Attendance message challenge ID does not match QR challenge".to_string(),
        );
        return Ok(result);
    }

    // Step 2: Parse and verify attendee signature (Ed25519).
    // The attendance message format:
    //   rcq:attend:v2|<workstation_id>|<session_id>|<challenge_id>|<attendee_id>|<device_id>|<timestamp>|<request_id>
    let message_parts: Vec<&str> = context.attendee_message.split('|').collect();
    if !matches!(message_parts.as_slice(), ["rcq:attend:v2", _, _, _, _, _, _, _]
        | ["rcq:attend:v3", _, _, _, _, _, _, _, _, _, _]) {
        result.reason = Some("Invalid attendance message format".to_string());
        return Ok(result);
    }

    let msg_workstation_id = message_parts[1];
    let msg_session_id = message_parts[2];
    let msg_challenge_id = message_parts[3];
    let msg_device_id = message_parts[5];
    let msg_request_id = message_parts[7];

    // Verify workstation binding
    if msg_workstation_id != context.workstation_id {
        result.reason = Some(
            "Attendance message workstation ID does not match expected workstation".to_string(),
        );
        return Ok(result);
    }

    // Verify session binding
    if msg_session_id != context.session_id {
        result.reason = Some(
            "Attendance message session ID does not match target session".to_string(),
        );
        return Ok(result);
    }

    // Verify challenge binding — signature must reference this exact challenge
    if msg_challenge_id != context.challenge_id {
        result.reason = Some(
            "Attendance message challenge ID does not match message context".to_string(),
        );
        return Ok(result);
    }

    // Verify request ID binding — signature must reference this exact request ID
    if msg_request_id != context.request_id {
        result.reason = Some(
            "Attendance message request ID does not match context request ID".to_string(),
        );
        return Ok(result);
    }

    let Some(device) = get_device_by_id(conn, msg_device_id)? else {
        result.reason = Some("Device not registered".into());
        return Ok(result);
    };
    if !device.is_active || device.workstation_id != context.workstation_id {
        result.reason = Some("Device has been revoked or belongs to a different workstation".into());
        return Ok(result);
    }
    if !verify_device_signature(&device.device_public_key, context.attendee_message, context.attendee_signature)? {
        result.reason = Some("Attendee device signature verification failed".into());
        return Ok(result);
    }
    result.device_id = Some(device.device_id);
    let msg_attendee_id = device.attendee_id.as_str();

    if let Some(location) = SessionLocation::load(conn, context.session_id).map_err(|err| err.to_string())? {
        if let Err(reason) = location.check(&message_parts, now) {
            result.reason = Some(reason.message().into());
            return Ok(result);
        }
    }

    // Step 4: Check session eligibility (frozen eligibility)
    let eligible = check_session_eligibility(conn, context.session_id, msg_attendee_id)?;

    if !eligible {
        result.reason = Some("Attendee is not eligible for this session".to_string());
        return Ok(result);
    }

    result.attendee_id = Some(msg_attendee_id.to_string());

    // Step 5: Check for duplicate attendance
    let duplicate = check_duplicate_attendance(conn, context.session_id, msg_attendee_id)?;

    if duplicate {
        result.reason = Some(
            "Attendance record already exists for this attendee and session".to_string(),
        );
        return Ok(result);
    }

    // All checks passed
    result.valid = true;
    Ok(result)
}

/// Record a verified attendance check-in atomically.
///
/// This function performs all verification checks inside a single database
/// transaction and inserts the attendance record only if every check passes.
/// This prevents race conditions where a session status or device state could
/// change between verification and insertion.
///
/// Attendee identity is resolved from the registered device record, not from
/// any client-supplied attendee ID. The request_id is cryptographically bound
/// to the signed attendance message (rcq:attend:v2), preventing request ID
/// substitution and replay attacks at the signature level. Database uniqueness
/// constraints on (session_id, attendee_id) and request_id provide additional
/// independent protection.
///
/// # Parameters
/// - `conn`: A mutable database connection. The function begins and manages
///   its own transaction internally.
/// - `context`: The verification context including challenge, signature, and
///   request_id data. The request_id must match the one in the signed message.
///
/// Returns an `AttendanceRecordResult` indicating success or the specific
/// failure reason.
pub fn record_attendance_verified(
    conn: &mut Connection,
    context: &VerificationContext<'_>,
) -> Result<AttendanceRecordResult, String> {
    let now = Utc::now().timestamp();
    let checked_in_at = Utc::now().to_rfc3339();

    // Begin a transaction so all checks and the insert are atomic.
    let mut tx = conn.transaction().map_err(|e| e.to_string())?;

    // Step 1: Verify QR challenge exists and is active in storage.
    let challenge_record: Option<(String, String, i64, String)> = tx
        .query_row(
            "SELECT challenge_id, session_id, is_active, expires_at
             FROM session_qr_challenges
             WHERE challenge_id = ?1
             ORDER BY issued_at DESC LIMIT 1",
            [context.challenge_id],
            |row| Ok((
                row.get(0)?,
                row.get(1)?,
                row.get::<_, i64>(2)?,
                row.get(3)?,
            )),
        )
        .optional()
        .map_err(|e| format!("Failed to look up challenge in storage: {}", e))?;

    let (stored_challenge_id, stored_session_id, is_active, _expires_at_str) =
        challenge_record
            .ok_or_else(|| "QR challenge not found in storage".to_string())?;

    // Challenge must not have been invalidated.
    if is_active != 1 {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "QR challenge has been invalidated".to_string(),
        });
    }

    // Challenge must belong to the intended session.
    if stored_session_id != context.session_id {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "QR challenge belongs to a different session".to_string(),
        });
    }

    // Verify the challenge ID matches.
    if stored_challenge_id != context.challenge_id {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "QR challenge ID does not match stored challenge".to_string(),
        });
    }

    // Step 2: Verify the session is currently In Progress.
    let session_status: Option<String> = tx
        .query_row(
            "SELECT status FROM sessions WHERE id = ?1",
            [context.session_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed to look up session status: {}", e))?;

    let session_status =
        session_status.ok_or_else(|| "Session not found for QR challenge".to_string())?;

    if session_status != "In Progress" {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::SessionNotInProgress { status: session_status });
    }

    // Step 3: Verify challenge HMAC signature and expiry.
    let challenge_payload: QrChallengePayload = serde_json::from_str(context.challenge_payload)
        .map_err(|e| format!("Invalid challenge payload JSON: {}", e))?;

    if challenge_payload.v != QR_PROTOCOL_VERSION {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: format!(
                "Unsupported QR protocol version: {}",
                challenge_payload.v
            ),
        });
    }

    if challenge_payload.sid != context.session_id {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "QR challenge session ID does not match target session".to_string(),
        });
    }

    // Check challenge expiry from the signed payload.
    if now > challenge_payload.exp {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "QR challenge has expired".to_string(),
        });
    }

    let canonical = canonical_payload_json(&challenge_payload);
    if !verify_payload(context.hmac_secret, canonical.as_bytes(), context.challenge_signature) {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "QR challenge signature verification failed".to_string(),
        });
    }

    // Verify challenge ID binding.
    if context.challenge_id != challenge_payload.cid {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "Attendance message challenge ID does not match QR challenge".to_string(),
        });
    }

    // Step 4: Parse and verify attendee signature (Ed25519).
    let message_parts: Vec<&str> = context.attendee_message.split('|').collect();
    if !matches!(message_parts.as_slice(), ["rcq:attend:v2", _, _, _, _, _, _, _]
        | ["rcq:attend:v3", _, _, _, _, _, _, _, _, _, _]) {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "Invalid attendance message format".to_string(),
        });
    }

    let msg_workstation_id = message_parts[1];
    let msg_session_id = message_parts[2];
    let msg_challenge_id = message_parts[3];
    let _msg_attendee_id = message_parts[4]; // Not trusted - resolved from device below
    let msg_device_id = message_parts[5];
    let msg_request_id = message_parts[7];

    // Verify workstation binding.
    if msg_workstation_id != context.workstation_id {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "Attendance message workstation ID does not match expected workstation"
                .to_string(),
        });
    }

    // Verify session binding.
    if msg_session_id != context.session_id {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "Attendance message session ID does not match target session".to_string(),
        });
    }

    // Verify challenge binding.
    if msg_challenge_id != context.challenge_id {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "Attendance message challenge ID does not match message context".to_string(),
        });
    }

    // Verify request ID binding — must match the context request ID exactly,
    // which was cryptographically signed by the device.
    if msg_request_id != context.request_id {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "Attendance message request ID does not match context request ID".to_string(),
        });
    }

    // Step 5: Resolve attendee identity from the registered device (NOT from client-supplied ID).
    let device = get_device_by_id(&tx, msg_device_id)
        .map_err(|e| format!("Failed to look up device: {}", e))?;

    let device = match device {
        Some(d) => d,
        None => {
            tx.rollback().map_err(|e| e.to_string())?;
            return Ok(AttendanceRecordResult::InvalidDevice {
                reason: "Device not registered".to_string(),
            })
        }
    };

    if !device.is_active {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::InvalidDevice {
            reason: "Device has been revoked".to_string(),
        });
    }

    if device.workstation_id != context.workstation_id {
        return Ok(AttendanceRecordResult::InvalidDevice {
            reason: "Device belongs to a different workstation".into(),
        });
    }
    if !verify_device_signature(&device.device_public_key, context.attendee_message, context.attendee_signature)? {
        return Ok(AttendanceRecordResult::InvalidChallenge {
            reason: "Attendee device signature verification failed".into(),
        });
    }

    if let Some(location) = SessionLocation::load(&tx, context.session_id).map_err(|err| err.to_string())? {
        if let Err(reason) = location.check(&message_parts, now) {
            return Ok(AttendanceRecordResult::LocationRejected { reason });
        }
    }

    // The attendee_id from the device record is authoritative.
    let resolved_attendee_id = &device.attendee_id;

    // Step 6: Check session eligibility for the resolved attendee.
    let eligible = check_session_eligibility(&tx, context.session_id, resolved_attendee_id)?;

    if !eligible {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::IneligibleAttendee {
            attendee_id: resolved_attendee_id.clone(),
        });
    }

    // Step 7: Check for duplicate attendance (UNIQUE constraint on session_id + attendee_id).
    let duplicate = check_duplicate_attendance(&tx, context.session_id, resolved_attendee_id)?;

    if duplicate {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::DuplicateAttendance {
            attendee_id: resolved_attendee_id.clone(),
            session_id: context.session_id.to_string(),
        });
    }

    // Step 8: Check for replayed request ID (UNIQUE constraint on request_id).
    let existing_request: Option<String> = tx
        .query_row(
            "SELECT request_id FROM attendance_records WHERE request_id = ?1",
            [context.request_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed to check request ID: {}", e))?;

    if existing_request.is_some() {
        tx.rollback().map_err(|e| e.to_string())?;
        return Ok(AttendanceRecordResult::ReplayedRequest {
            request_id: context.request_id.to_string(),
        });
    }

    // Step 9: Insert the attendance record.
    let attendance_id = Uuid::new_v4().to_string();

    tx.execute(
        "INSERT INTO attendance_records (
            id, session_id, attendee_id, checked_in_at, request_id, source
        ) VALUES (?1, ?2, ?3, ?4, ?5, 'verified')",
        rusqlite::params![
            attendance_id,
            context.session_id,
            resolved_attendee_id,
            checked_in_at,
            context.request_id
        ],
    )
    .map_err(|e| format!("Failed to insert attendance record: {}", e))?;

    tx.commit().map_err(|e| e.to_string())?;

    Ok(AttendanceRecordResult::Recorded {
        attendee_id: resolved_attendee_id.clone(),
        device_id: msg_device_id.to_string(),
        session_id: context.session_id.to_string(),
        checked_in_at,
    })
}

// ============================================================================
// Individual Verification Functions (for granular use)
// ============================================================================

/// Verify a QR challenge signature using the HMAC secret key.
pub fn verify_qr_challenge(
    hmac_secret: &[u8],
    challenge_payload: &str,
    challenge_signature: &str,
    expected_session_id: &str,
) -> Result<bool, String> {
    let payload: QrChallengePayload = serde_json::from_str(challenge_payload)
        .map_err(|e| format!("Invalid challenge payload JSON: {}", e))?;

    // Check protocol version
    if payload.v != QR_PROTOCOL_VERSION {
        return Ok(false);
    }

    // Check session binding
    if payload.sid != expected_session_id {
        return Ok(false);
    }

    // Check expiry
    let now = Utc::now().timestamp();
    if now > payload.exp {
        return Ok(false);
    }

    // Verify HMAC signature
    let canonical = canonical_payload_json(&payload);
    Ok(verify_payload(hmac_secret, canonical.as_bytes(), challenge_signature))
}

/// Verify an Ed25519 signature from an attendee device.
pub fn verify_device_signature(
    device_public_key_b64: &str,
    message: &str,
    signature_b64: &str,
) -> Result<bool, String> {
    let pub_bytes = base64_decode(device_public_key_b64)
        .map_err(|e| format!("Invalid device public key: {}", e))?;
    let public_key: VerifyingKey = pub_bytes.as_slice()
        .try_into()
        .map_err(|_| "Invalid Ed25519 public key length".to_string())?;

    let sig_bytes = base64_decode(signature_b64)
        .map_err(|e| format!("Invalid signature: {}", e))?;
    let signature: EdSignature = sig_bytes.as_slice()
        .try_into()
        .map_err(|_| "Invalid signature length".to_string())?;

    Ok(public_key.verify(message.as_bytes(), &signature).is_ok())
}

/// Check if a device is active and not revoked.
pub fn check_device_status(
    conn: &Connection,
    device_id: &str,
) -> Result<bool, String> {
    let device = get_device_by_id(conn, device_id)?;
    Ok(device.is_some() && device.unwrap().is_active)
}

/// Check if an attendee is eligible for a session (frozen eligibility).
pub fn check_session_eligibility(
    conn: &Connection,
    session_id: &str,
    attendee_id: &str,
) -> Result<bool, String> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM session_eligibility
         WHERE session_id = ?1 AND attendee_id = ?2",
        [session_id, attendee_id],
        |row| row.get(0),
    ).map_err(|e| e.to_string())?;

    Ok(count > 0)
}

/// Check if an attendance record already exists (duplicate detection).
pub fn check_duplicate_attendance(
    conn: &Connection,
    session_id: &str,
    attendee_id: &str,
) -> Result<bool, String> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM attendance_records
         WHERE session_id = ?1 AND attendee_id = ?2",
        [session_id, attendee_id],
        |row| row.get(0),
    ).map_err(|e| e.to_string())?;

    Ok(count > 0)
}

/// Verify that a workstation ID matches the expected identity.
pub fn verify_workstation_identity(
    expected_id: &str,
    actual_id: &str,
) -> Result<bool, String> {
    Ok(expected_id == actual_id)
}

/// Construct the domain-separated attendance message for signing.
/// Format: rcq:attend:v2|<workstation_id>|<session_id>|<challenge_id>|<attendee_id>|<device_id>|<timestamp>|<request_id>
/// The challenge_id field binds the signature to a specific QR challenge,
/// preventing replay of a signature captured under one challenge against another.
/// The request_id field binds the signature to a specific client request,
/// preventing request ID substitution attacks.
pub fn build_attendance_message(
    workstation_id: &str,
    session_id: &str,
    challenge_id: &str,
    attendee_id: &str,
    device_id: &str,
    timestamp: i64,
    request_id: &str,
) -> String {
    format!(
        "rcq:attend:v2|{}|{}|{}|{}|{}|{}|{}",
        workstation_id, session_id, challenge_id, attendee_id, device_id, timestamp, request_id
    )
}

// ============================================================================
// Internal Database Helpers
// ============================================================================

/// Get device by ID (for verification).
fn get_device_by_id(
    conn: &Connection,
    device_id: &str,
) -> Result<Option<DeviceView>, String> {
    let result: Option<(String, String, String, String, i64)> = conn
        .query_row(
            "SELECT device_id, attendee_id, workstation_id, device_public_key, is_active
             FROM attendee_devices
             WHERE device_id = ?1",
            [device_id],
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

    Ok(result.map(|(did, aid, wid, dpk, active)| {
        DeviceView {
            device_id: did,
            attendee_id: aid,
            workstation_id: wid,
            device_public_key: dpk,
            is_active: active == 1,
        }
    }))
}
