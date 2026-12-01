//! Transport-Independent Communication Models for RollCall Phase 2.
//!
//! Defines versioned request/response models for communication between
//! workstations and the central Amazon API Gateway / Lambda backend.
//!
//! These models are transport-independent: they serialize to JSON and can
//! be carried over AWS API Gateway WebSocket, HTTPS, or any future
//! transport without modification. No AWS resources are referenced or
//! created here; this module only defines the data contracts.
//!
//! ## Security Model
//!
//! AWS API Gateway and AWS Lambda are a **ciphertext-only relay**. Lambda
//! functions never possess the private keys required to decrypt attendance
//! payloads. End-to-end encryption is performed client-to-device using
//! X25519 key agreement and an AEAD cipher (AES-256-GCM). The gateway
//! routes encrypted envelopes using authenticated routing metadata but
//! cannot read their contents.
//!
//! CloudWatch must never log private keys, raw enrollment tokens,
//! authentication credentials, plaintext attendance details, personal
//! attendee information, or complete sensitive request payloads.
//!
//! ## Message Framing
//!
//! Every message sent over the transport is a JSON object with a common
//! envelope:
//!   - `msg_type`: discriminator for the message kind
//!   - `msg_id`: unique client-generated correlation ID
//!   - `timestamp`: ISO 8601 UTC timestamp of message creation
//!   - `workstation_id`: the sending workstation's identity
//!   - `payload`: message-specific payload
//!
//! ## Domain Separation
//!
//! All payloads are prefixed with a protocol version string
//! (e.g. `rcq:reg:v1`, `rcq:enroll:v1`, `rcq:attend:v1`) to prevent
//! cross-protocol confusion and enable future versioning.

use base64::Engine;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ============================================================================
// Protocol Version Constants
// ============================================================================

/// Transport protocol version.
pub const TRANSPORT_PROTOCOL_VERSION: u8 = 1;

/// End-to-end encryption protocol version.
pub const E2EE_PROTOCOL_VERSION: u8 = 1;

/// Encryption algorithm identifier for envelope encryption.
/// X25519 key agreement + HKDF-SHA256 key derivation + AES-256-GCM
/// authenticated encryption. X25519 alone is not an encryption protocol;
/// this construction follows RFC 7748 (X25519) and RFC 5869 (HKDF)
/// combined with NIST SP 800-38D (GCM).
pub const E2EE_ALGORITHM: &str = "X25519-HKDF-SHA256-AES256-GCM";

// ============================================================================
// Common Message Envelope
// ============================================================================

/// Message type discriminators.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MessageType {
    WorkstationRegistration,
    WorkstationRegistrationResponse,
    DeviceEnrollment,
    DeviceEnrollmentResponse,
    AttendanceSubmission,
    AttendanceConfirmation,
    DeviceRevocation,
    DeviceRevocationResponse,
    Heartbeat,
    HeartbeatAck,
    Error,
}

/// Top-level envelope for all transport messages.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportEnvelope {
    pub msg_type: MessageType,
    pub msg_id: String,
    pub timestamp: String,
    pub workstation_id: String,
    pub payload: serde_json::Value,
}

impl TransportEnvelope {
    /// Create a new envelope with a generated message ID and current timestamp.
    pub fn new(msg_type: MessageType, workstation_id: &str, payload: serde_json::Value) -> Self {
        Self {
            msg_type,
            msg_id: Uuid::new_v4().to_string(),
            timestamp: Utc::now().to_rfc3339(),
            workstation_id: workstation_id.to_string(),
            payload,
        }
    }

    /// Serialize the envelope to a JSON string for transport.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Deserialize an envelope from a JSON string received over transport.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

// ============================================================================
// End-to-End Encrypted Envelope (rcq:e2ee:v1)
// ============================================================================

/// Encrypted payload wrapper for end-to-end protected attendance messages.
/// The envelope carries metadata needed for routing and decryption, while
/// the `ciphertext` field contains the AEAD-encrypted payload that only
/// the intended recipient device can decrypt. AWS Lambda never sees the
/// plaintext.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedEnvelope {
    pub version: u8,
    pub algorithm: String,
    pub sender_workstation_id: String,
    pub recipient_device_public_key: String,   // base64 Ed25519
    pub sender_ephemeral_public_key: String,    // base64 X25519 ephemeral
    pub nonce: String,                          // base64, 12 bytes for GCM
    pub ciphertext: String,                     // base64, AES-256-GCM ciphertext + tag
    pub auth_tag: String,                       // base64, included in ciphertext for clarity
}

/// Build an encrypted envelope for end-to-end protected attendance submission.
pub fn build_encrypted_envelope(
    sender_workstation_id: &str,
    recipient_device_public_key: &str,
    sender_ephemeral_public_key: &str,
    nonce: &[u8],
    ciphertext: &[u8],
    auth_tag: &[u8],
) -> EncryptedEnvelope {
    let base64 = base64::engine::general_purpose::URL_SAFE_NO_PAD;
    EncryptedEnvelope {
        version: E2EE_PROTOCOL_VERSION,
        algorithm: E2EE_ALGORITHM.to_string(),
        sender_workstation_id: sender_workstation_id.to_string(),
        recipient_device_public_key: recipient_device_public_key.to_string(),
        sender_ephemeral_public_key: sender_ephemeral_public_key.to_string(),
        nonce: base64.encode(nonce),
        ciphertext: base64.encode(ciphertext),
        auth_tag: base64.encode(auth_tag),
    }
}

// ============================================================================
// Workstation Registration (rcq:reg:v1)
// ============================================================================

/// Request: register a workstation with the central gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkstationRegistrationRequest {
    pub workstation_id: String,
    pub ed25519_public_key: String,   // base64
    pub x25519_public_key: String,    // base64
    pub identity_version: u8,
    pub protocol_version: u8,
}

/// Response: workstation registration acknowledged.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkstationRegistrationResponse {
    pub workstation_id: String,
    pub registered_at: String,
    pub gateway_id: Option<String>,   // assigned by gateway (optional in Phase 2)
    pub status: String,               // "registered" | "pending" | "rejected"
    pub reason: Option<String>,
}

// ============================================================================
// Device Enrollment (rcq:enroll:v1)
// ============================================================================

/// Request: enroll an attendee device through the gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceEnrollmentRequest {
    pub workstation_id: String,
    pub attendee_id: String,
    pub enrollment_token: String,     // one-time token issued by workstation
    pub device_public_key: String,    // base64 Ed25519
    pub device_name: Option<String>,
    pub proof_signature: String,      // base64 Ed25519 signature
    pub proof_message: String,        // the signed message
}

/// Response: device enrollment acknowledged.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceEnrollmentResponse {
    pub device_id: String,
    pub attendee_id: String,
    pub workstation_id: String,
    pub registered_at: String,
    pub status: String,               // "enrolled" | "rejected"
    pub reason: Option<String>,
}

// ============================================================================
// Attendance Submission (rcq:attend:v1)
// ============================================================================

/// Request: submit an attendance check-in through the gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceSubmissionRequest {
    pub workstation_id: String,
    pub session_id: String,
    pub attendee_id: String,
    pub device_id: String,
    pub timestamp: i64,               // unix seconds
    pub challenge_payload: String,    // JSON string of the QR challenge
    pub challenge_signature: String,  // base64 HMAC-SHA256
    pub attendee_message: String,     // rcq:attend:v1|... signed message
    pub attendee_signature: String,   // base64 Ed25519 signature
    pub attendee_device_public_key: String, // base64
}

/// Response: attendance submission acknowledged.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceSubmissionResponse {
    pub session_id: String,
    pub attendee_id: String,
    pub device_id: String,
    pub recorded_at: String,
    pub status: String,               // "accepted" | "rejected"
    pub reason: Option<String>,
}

// ============================================================================
// Attendance Confirmation (rcq:attend:confirm:v1)
// ============================================================================

/// Request: confirm attendance status back to the workstation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceConfirmationRequest {
    pub workstation_id: String,
    pub session_id: String,
    pub attendee_id: String,
    pub device_id: String,
    pub status: String,               // "confirmed" | "denied"
    pub reason: Option<String>,
    pub timestamp: i64,
}

/// Response: confirmation delivered.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceConfirmationResponse {
    pub session_id: String,
    pub attendee_id: String,
    pub delivered_at: String,
    pub status: String,
}

// ============================================================================
// Device Revocation (rcq:revoke:v1)
// ============================================================================

/// Request: revoke a device through the gateway.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceRevocationRequest {
    pub workstation_id: String,
    pub device_id: String,
    pub reason: Option<String>,
    pub timestamp: i64,
}

/// Response: revocation acknowledged.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceRevocationResponse {
    pub device_id: String,
    pub revoked_at: String,
    pub status: String,
}

// ============================================================================
// Heartbeat (rcq:hb:v1)
// ============================================================================

/// Request: heartbeat to keep WebSocket connection alive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeartbeatRequest {
    pub workstation_id: String,
    pub timestamp: i64,
}

/// Response: heartbeat acknowledgement.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeartbeatAck {
    pub workstation_id: String,
    pub server_timestamp: i64,
    pub status: String,
}

// ============================================================================
// Error
// ============================================================================

/// Transport-level error response.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportError {
    pub msg_id: Option<String>,       // echoes the original msg_id if known
    pub error_code: String,
    pub error_message: String,
    pub timestamp: String,
}

// ============================================================================
// WebSocket Connection Management
// ============================================================================

/// State of the WebSocket connection to the gateway.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Disconnected,
    Connecting,
    Connected,
    Reconnecting,
    Failed,
}

/// Connection metadata for the gateway WebSocket.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayConnectionInfo {
    pub connection_id: Option<String>,   // assigned by API Gateway
    pub endpoint_url: Option<String>,    // WSS URL for API Gateway
    pub state: ConnectionState,
    pub connected_at: Option<String>,
    pub last_heartbeat: Option<i64>,
    pub reconnect_attempts: u32,
}

impl Default for GatewayConnectionInfo {
    fn default() -> Self {
        Self {
            connection_id: None,
            endpoint_url: None,
            state: ConnectionState::Disconnected,
            connected_at: None,
            last_heartbeat: None,
            reconnect_attempts: 0,
        }
    }
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Build a workstation registration request payload.
pub fn build_registration_request(
    workstation_id: &str,
    ed25519_public_key: &str,
    x25519_public_key: &str,
    identity_version: u8,
) -> WorkstationRegistrationRequest {
    WorkstationRegistrationRequest {
        workstation_id: workstation_id.to_string(),
        ed25519_public_key: ed25519_public_key.to_string(),
        x25519_public_key: x25519_public_key.to_string(),
        identity_version,
        protocol_version: TRANSPORT_PROTOCOL_VERSION,
    }
}

/// Build an attendance submission request payload.
pub fn build_attendance_submission(
    workstation_id: &str,
    session_id: &str,
    attendee_id: &str,
    device_id: &str,
    timestamp: i64,
    challenge_payload: &str,
    challenge_signature: &str,
    attendee_message: &str,
    attendee_signature: &str,
    attendee_device_public_key: &str,
) -> AttendanceSubmissionRequest {
    AttendanceSubmissionRequest {
        workstation_id: workstation_id.to_string(),
        session_id: session_id.to_string(),
        attendee_id: attendee_id.to_string(),
        device_id: device_id.to_string(),
        timestamp,
        challenge_payload: challenge_payload.to_string(),
        challenge_signature: challenge_signature.to_string(),
        attendee_message: attendee_message.to_string(),
        attendee_signature: attendee_signature.to_string(),
        attendee_device_public_key: attendee_device_public_key.to_string(),
    }
}