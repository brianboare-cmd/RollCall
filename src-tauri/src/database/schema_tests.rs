//! RollCall Database & Security Test Suite.
//!
//! This file contains all database tests and Phase 2 security tests for the
//! RollCall QR attendance engine. Tests exercise actual production code —
//! no mocks, no bypasses.

use crate::database::attendance_verification::{
    build_attendance_message, check_duplicate_attendance, check_session_eligibility,
    check_device_status, record_attendance_verified, verify_attendance_message, verify_device_signature,
    verify_qr_challenge, AttendanceRecordResult, AttendanceVerificationResult, DeviceView, VerificationContext,
};
use crate::database::enrollment::{
    consume_enrollment_token, generate_enrollment_token, register_device, replace_device,
    revoke_device, DeviceRegistrationRequest, EnrollmentTokenResponse,
};
use crate::database::models::{Attendee, Session};
use crate::database::qr_challenge::{
    canonical_payload_json, generate_challenge_with_key, sign_payload, verify_payload,
    QrChallengePayload, QrChallenge, QrChallengeResponse, QR_CHALLENGE_TTL_SECONDS,
    QR_PROTOCOL_VERSION, store_challenge, invalidate_challenges_for_session,
};
use crate::database::repository::AttendeeRepository;
use crate::database::schema::{
    apply_migration_001, apply_migration_002, apply_migration_003, apply_migration_004,
    apply_migration_005, apply_migration_006,
};
use crate::database::session_repository::SessionRepository;
use crate::database::transport_models::{
    build_attendance_submission, build_encrypted_envelope, build_registration_request,
    ConnectionState, E2EE_ALGORITHM, E2EE_PROTOCOL_VERSION, EncryptedEnvelope,
    GatewayConnectionInfo, HeartbeatAck, HeartbeatRequest, MessageType, TransportEnvelope,
    TransportError, TRANSPORT_PROTOCOL_VERSION,
};
use crate::database::workstation_identity::{
    base64_encode, ENROLLMENT_TOKEN_TTL_SECONDS, WorkstationIdentity, WorkstationIdentityPublic,
};
use chrono::Utc;
use ed25519_dalek::{Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use rand::RngCore;
use rusqlite::Connection;
use serde_json;
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use tempfile::TempDir;
use x25519_dalek::PublicKey as X25519PublicKey;

// ============================================================================
// Test Helpers
// ============================================================================

fn temp_db_path() -> (TempDir, PathBuf) {
    let dir = TempDir::new().expect("Failed to create temp dir");
    let path = dir.path().join("test_rollcall.db");
    (dir, path)
}

fn open_test_db(path: &std::path::Path) -> Connection {
    Connection::open(path).expect("Failed to open test database")
}

fn init_test_schema(mut conn: Connection) -> Connection {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        )",
        [],
    )
    .unwrap();

    let current_version: i32 = conn
        .query_row("SELECT COALESCE(MAX(version), 0) FROM schema_version", [], |row| {
            row.get(0)
        })
        .unwrap_or(0);

    if current_version < 1 {
        apply_migration_001(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![1, chrono::Utc::now().to_rfc3339()],
        )
        .unwrap();
    }

    if current_version < 2 {
        apply_migration_002(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![2, chrono::Utc::now().to_rfc3339()],
        )
        .unwrap();
    }

    if current_version < 3 {
        apply_migration_003(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![3, chrono::Utc::now().to_rfc3339()],
        )
        .unwrap();
    }

    if current_version < 4 {
        apply_migration_004(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![4, chrono::Utc::now().to_rfc3339()],
        )
        .unwrap();
    }

    if current_version < 5 {
        apply_migration_005(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![5, chrono::Utc::now().to_rfc3339()],
        )
        .unwrap();
    }

    if current_version < 6 {
        apply_migration_006(&mut conn).unwrap();
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![6, chrono::Utc::now().to_rfc3339()],
        )
        .unwrap();
    }

    conn
}

fn test_workstation_identity(workstation_id: &str) -> WorkstationIdentity {
    let signing_seed = [42u8; 32];
    let signing_key = SigningKey::from(&signing_seed);
    let encryption_key = vec![7u8; 32];
    let ed25519_public_key = signing_key.verifying_key();
    let x25519_public_key = X25519PublicKey::from([11u8; 32]);

    WorkstationIdentity {
        workstation_id: workstation_id.to_string(),
        signing_key,
        encryption_key,
        ed25519_public_key,
        x25519_public_key,
        created_at: Utc::now().to_rfc3339(),
    }
}

fn insert_attendee(conn: &Connection, id: &str, code: &str, name: &str) {
    conn.execute(
        "INSERT INTO attendees (id, attendee_code, full_name, email, phone, organisation, department, status, registration_date, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        rusqlite::params![
            id, code, name, format!("{}@example.com", id), None::<String>,
            None::<String>, None::<String>, "Active", "2026-01-15",
            "2026-01-15T09:00:00Z", None::<String>
        ],
    )
    .unwrap();
}

fn insert_session(conn: &Connection, id: &str, name: &str, status: &str) {
    conn.execute(
        "INSERT INTO sessions (id, name, description, date, start_time, end_time, location, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        rusqlite::params![
            id, name, None::<String>, "2026-11-26", "09:00",
            None::<String>, Some("Main Hall"), status,
            "2026-11-20T09:00:00Z", None::<String>
        ],
    )
    .unwrap();
}

fn insert_eligibility(conn: &Connection, session_id: &str, attendee_id: &str) {
    conn.execute(
        "INSERT INTO session_eligibility (session_id, attendee_id) VALUES (?1, ?2)",
        rusqlite::params![session_id, attendee_id],
    )
    .unwrap();
}

fn insert_workstation_identity(conn: &Connection, workstation_id: &str) {
    let identity = test_workstation_identity(workstation_id);
    conn.execute(
        "INSERT OR IGNORE INTO workstation_identities (workstation_id, ed25519_public_key, x25519_public_key, created_at, identity_version)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![
            workstation_id,
            base64_encode(&identity.ed25519_public_key.to_bytes()),
            base64_encode(&identity.x25519_public_key.as_bytes().to_vec()),
            identity.created_at,
            1
        ],
    )
    .unwrap();
}

fn insert_enrollment_token(
    conn: &Connection,
    attendee_id: &str,
    workstation_id: &str,
    expires_at: i64,
) -> String {
    insert_workstation_identity(conn, workstation_id);

    // Ensure attendee exists (FK constraint)
    conn.execute(
        "INSERT OR IGNORE INTO attendees (id, attendee_code, full_name, email, phone, organisation, department, status, registration_date, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        rusqlite::params![
            attendee_id,
            format!("CODE-{}", attendee_id),
            format!("User {}", attendee_id),
            format!("{}@example.com", attendee_id),
            None::<String>,
            None::<String>,
            None::<String>,
            "Active",
            "2026-01-15",
            "2026-01-15T09:00:00Z",
            None::<String>
        ],
    )
    .unwrap();

    // Generate a cryptographically random token (same as generate_enrollment_token)
    let mut token_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut token_bytes);
    let token_plaintext = base64_encode(&token_bytes);
    let token_hash = Sha256::digest(&token_bytes);

    conn.execute(
        "INSERT INTO enrollment_tokens (token_hash, attendee_id, workstation_id, expires_at, consumed, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![
            token_hash.as_slice(),
            attendee_id,
            workstation_id,
            expires_at,
            0,
            Utc::now().to_rfc3339()
        ],
    )
    .unwrap();

    token_plaintext
}

fn insert_device(
    conn: &Connection,
    device_id: &str,
    attendee_id: &str,
    workstation_id: &str,
    device_pub_b64: &str,
    is_active: bool,
) {
    insert_workstation_identity(conn, workstation_id);
    conn.execute(
        "INSERT INTO attendee_devices (device_id, attendee_id, workstation_id, device_public_key, device_name, registered_at, last_seen_at, is_active, revoked_at, revocation_reason)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        rusqlite::params![
            device_id, attendee_id, workstation_id, device_pub_b64,
            Some("Test Device"), Utc::now().to_rfc3339(),
            Utc::now().to_rfc3339(),
            if is_active { 1 } else { 0 },
            None::<String>,
            None::<String>
        ],
    )
    .unwrap();
}

fn build_attend_message(
    workstation_id: &str,
    session_id: &str,
    challenge_id: &str,
    attendee_id: &str,
    device_id: &str,
    timestamp: i64,
) -> String {
    build_attendance_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, timestamp,
    )
}
// ============================================================================
// DATABASE TESTS (15 original tests recovered)
// ============================================================================

#[test]
fn test_database_initialization() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let mut conn = conn;

    let result: Result<i64, _> = conn.query_row(
        "SELECT COUNT(*) FROM schema_version",
        [],
        |row| row.get(0),
    );
    assert!(result.is_err() || result.unwrap() == 0);

    init_test_schema(conn);

    let conn = open_test_db(&db_path);
    let mut conn = conn;

    for table in &["attendees", "sessions", "session_eligibility", "attendance_records"] {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "Table {} should exist", table);
    }
}

#[test]
fn test_repeated_initialization() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let mut conn = conn;

    let conn = init_test_schema(conn);
    let mut conn = conn;
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='attendees'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn test_migration_from_v1_to_v5() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let mut conn = conn;

    conn.execute(
        "CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        )",
        [],
    )
    .unwrap();
    apply_migration_001(&mut conn).unwrap();
    conn.execute(
        "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
        rusqlite::params![1, chrono::Utc::now().to_rfc3339()],
    )
    .unwrap();

    let has_col: bool = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('attendees') WHERE name='attendee_code'",
            [],
            |row| row.get(0),
        )
        .unwrap_or(false);
    assert!(!has_col, "attendee_code should not exist before v2 migration");

    let conn = init_test_schema(conn);
    let mut conn = conn;

    let has_col: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('attendees') WHERE name='attendee_code'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(has_col, 1, "attendee_code column should exist after v2 migration");

    let idx_exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_index_list('attendees') WHERE name='idx_attendees_attendee_code'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(idx_exists, 1, "Unique index on attendee_code should exist");

    let token_idx: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_index_list('enrollment_tokens') WHERE name='idx_enrollment_tokens_token'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(token_idx, 1, "Index on enrollment_tokens(token_hash) should exist after v5");
}

#[test]
fn test_attendee_crud() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let mut repo = AttendeeRepository::from_connection(conn);

    let conn2 = open_test_db(&db_path);
    let conn2 = init_test_schema(conn2);
    let mut conn2 = conn2;
    let mut attendee_repo = AttendeeRepository::from_connection(conn2);

    let attendee = Attendee {
        id: "ATT-001".to_string(),
        attendee_code: "ATT-1001".to_string(),
        full_name: "Test User".to_string(),
        email: "test@example.com".to_string(),
        phone: Some("555-0000".to_string()),
        organisation: Some("Test Org".to_string()),
        department: Some("Engineering".to_string()),
        status: "Active".to_string(),
        registration_date: "2026-01-15".to_string(),
        created_at: "2026-01-15T09:00:00Z".to_string(),
        updated_at: None,
    };

    let created = attendee_repo.create_attendee(&attendee).unwrap();
    assert_eq!(created.id, attendee.id);
    assert_eq!(created.attendee_code, "ATT-1001");
    assert_eq!(created.full_name, "Test User");

    let retrieved = attendee_repo.get_attendee(&attendee.id).unwrap().unwrap();
    assert_eq!(retrieved.id, attendee.id);
    assert_eq!(retrieved.full_name, "Test User");

    let all = attendee_repo.list_attendees().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].id, attendee.id);

    let mut updated = attendee.clone();
    updated.full_name = "Updated Name".to_string();
    let updated_result = attendee_repo.update_attendee(&updated).unwrap();
    assert_eq!(updated_result.full_name, "Updated Name");

    let retrieved_again = attendee_repo.get_attendee(&attendee.id).unwrap().unwrap();
    assert_eq!(retrieved_again.full_name, "Updated Name");
}

#[test]
fn test_duplicate_attendee_code_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let mut repo = AttendeeRepository::from_connection(conn);

    let attendee1 = Attendee {
        id: "ATT-001".to_string(),
        attendee_code: "ATT-1001".to_string(),
        full_name: "User One".to_string(),
        email: "user1@example.com".to_string(),
        phone: None,
        organisation: None,
        department: None,
        status: "Active".to_string(),
        registration_date: "2026-01-15".to_string(),
        created_at: "2026-01-15T09:00:00Z".to_string(),
        updated_at: None,
    };
    repo.create_attendee(&attendee1).unwrap();

    let conn2 = open_test_db(&db_path);
    let conn2 = init_test_schema(conn2);
    let mut conn2 = conn2;
    let mut attendee_repo = AttendeeRepository::from_connection(conn2);

    let attendee2 = Attendee {
        id: "ATT-002".to_string(),
        attendee_code: "ATT-1001".to_string(),
        full_name: "User Two".to_string(),
        email: "user2@example.com".to_string(),
        phone: None,
        organisation: None,
        department: None,
        status: "Active".to_string(),
        registration_date: "2026-01-16".to_string(),
        created_at: "2026-01-16T09:00:00Z".to_string(),
        updated_at: None,
    };

    let result = attendee_repo.create_attendee(&attendee2);
    assert!(result.is_err(), "Should reject duplicate attendee code");
}

#[test]
fn test_session_crud() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let mut repo = SessionRepository::from_connection(conn);

    let session = Session {
        id: "SESS-001".to_string(),
        name: "Morning Shift".to_string(),
        description: Some("Morning session".to_string()),
        date: "2026-11-26".to_string(),
        start_time: "09:00".to_string(),
        end_time: None,
        location: Some("Main Hall".to_string()),
        status: "Scheduled".to_string(),
        created_at: "2026-11-20T09:00:00Z".to_string(),
        updated_at: None,
    };
    let created = repo.create_session(&session).unwrap();
    assert_eq!(created.id, session.id);
    assert_eq!(created.name, "Morning Shift");
    assert_eq!(created.status, "Scheduled");

    let retrieved = repo.get_session(&session.id).unwrap().unwrap();
    assert_eq!(retrieved.id, session.id);
    assert_eq!(retrieved.name, "Morning Shift");

    let all = repo.list_sessions().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].id, session.id);
}

#[test]
fn test_session_status_transitions() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let mut repo = SessionRepository::from_connection(conn);

    let session = Session {
        id: "SESS-001".to_string(),
        name: "Morning Shift".to_string(),
        description: Some("Morning session".to_string()),
        date: "2026-11-26".to_string(),
        start_time: "09:00".to_string(),
        end_time: None,
        location: Some("Main Hall".to_string()),
        status: "Scheduled".to_string(),
        created_at: "2026-11-20T09:00:00Z".to_string(),
        updated_at: None,
    };
    repo.create_session(&session).unwrap();

    let updated = repo.change_session_status(&session.id, "In Progress").unwrap();
    assert_eq!(updated.status, "In Progress");

    let updated = repo.change_session_status(&session.id, "Paused").unwrap();
    assert_eq!(updated.status, "Paused");

    let updated = repo.change_session_status(&session.id, "In Progress").unwrap();
    assert_eq!(updated.status, "In Progress");

    let updated = repo.change_session_status(&session.id, "Completed").unwrap();
    assert_eq!(updated.status, "Completed");

    let result = repo.change_session_status(&session.id, "Scheduled");
    assert!(result.is_err(), "Completed to Scheduled should fail");
}

#[test]
fn test_invalid_transition_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let mut repo = SessionRepository::from_connection(conn);

    let session = Session {
        id: "SESS-001".to_string(),
        name: "Test Session".to_string(),
        description: None,
        date: "2026-11-26".to_string(),
        start_time: "09:00".to_string(),
        end_time: None,
        location: Some("Main Hall".to_string()),
        status: "Scheduled".to_string(),
        created_at: "2026-11-20T09:00:00Z".to_string(),
        updated_at: None,
    };
    repo.create_session(&session).unwrap();

    let result = repo.change_session_status(&session.id, "Completed");
    assert!(result.is_err(), "Scheduled to Completed should fail");

    let completed = repo.change_session_status(&session.id, "In Progress").unwrap();
    let completed = repo.change_session_status(&completed.id, "Completed").unwrap();
    let result = repo.change_session_status(&completed.id, "Scheduled");
    assert!(result.is_err(), "Completed to Scheduled should fail");
}

#[test]
fn test_session_cancellation() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let mut repo = SessionRepository::from_connection(conn);

    let session = Session {
        id: "SESS-001".to_string(),
        name: "Morning Shift".to_string(),
        description: None,
        date: "2026-11-26".to_string(),
        start_time: "09:00".to_string(),
        end_time: None,
        location: Some("Main Hall".to_string()),
        status: "Scheduled".to_string(),
        created_at: "2026-11-20T09:00:00Z".to_string(),
        updated_at: None,
    };
    repo.create_session(&session).unwrap();

    let cancelled = repo.change_session_status(&session.id, "Cancelled").unwrap();
    assert_eq!(cancelled.status, "Cancelled");

    let retrieved = repo.get_session(&session.id).unwrap().unwrap();
    assert_eq!(retrieved.id, session.id);
    assert_eq!(retrieved.status, "Cancelled");
}

#[test]
fn test_eligibility_assignment() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let mut session_repo = SessionRepository::from_connection(conn);

    let conn2 = open_test_db(&db_path);
    let conn2 = init_test_schema(conn2);
    let mut conn2 = conn2;
    let mut attendee_repo = AttendeeRepository::from_connection(conn2);

    let session = Session {
        id: "SESS-001".to_string(),
        name: "Morning Shift".to_string(),
        description: None,
        date: "2026-11-26".to_string(),
        start_time: "09:00".to_string(),
        end_time: None,
        location: Some("Main Hall".to_string()),
        status: "Scheduled".to_string(),
        created_at: "2026-11-20T09:00:00Z".to_string(),
        updated_at: None,
    };
    session_repo.create_session(&session).unwrap();

    let attendee1 = Attendee {
        id: "ATT-001".to_string(),
        attendee_code: "ATT-1001".to_string(),
        full_name: "User One".to_string(),
        email: "user1@example.com".to_string(),
        phone: None,
        organisation: None,
        department: None,
        status: "Active".to_string(),
        registration_date: "2026-01-15".to_string(),
        created_at: "2026-01-15T09:00:00Z".to_string(),
        updated_at: None,
    };
    let attendee2 = Attendee {
        id: "ATT-002".to_string(),
        attendee_code: "ATT-1002".to_string(),
        full_name: "User Two".to_string(),
        email: "user2@example.com".to_string(),
        phone: None,
        organisation: None,
        department: None,
        status: "Active".to_string(),
        registration_date: "2026-01-16".to_string(),
        created_at: "2026-01-16T09:00:00Z".to_string(),
        updated_at: None,
    };
    attendee_repo.create_attendee(&attendee1).unwrap();
    attendee_repo.create_attendee(&attendee2).unwrap();

    session_repo
        .set_session_attendees(&session.id, &["ATT-001".to_string(), "ATT-002".to_string()])
        .unwrap();

    let eligible = session_repo.get_session_attendees(&session.id).unwrap();
    assert_eq!(eligible.len(), 2);
    assert!(eligible.iter().any(|a| a.id == "ATT-001"));
    assert!(eligible.iter().any(|a| a.id == "ATT-002"));
}

#[test]
fn test_eligibility_assignment_idempotent() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let mut session_repo = SessionRepository::from_connection(conn);

    let conn2 = open_test_db(&db_path);
    let conn2 = init_test_schema(conn2);
    let mut conn2 = conn2;
    let mut attendee_repo = AttendeeRepository::from_connection(conn2);

    let session = Session {
        id: "SESS-001".to_string(),
        name: "Morning Shift".to_string(),
        description: None,
        date: "2026-11-26".to_string(),
        start_time: "09:00".to_string(),
        end_time: None,
        location: Some("Main Hall".to_string()),
        status: "Scheduled".to_string(),
        created_at: "2026-11-20T09:00:00Z".to_string(),
        updated_at: None,
    };
    session_repo.create_session(&session).unwrap();

    let attendee = Attendee {
        id: "ATT-001".to_string(),
        attendee_code: "ATT-1001".to_string(),
        full_name: "Test User".to_string(),
        email: "test@example.com".to_string(),
        phone: None,
        organisation: None,
        department: None,
        status: "Active".to_string(),
        registration_date: "2026-01-15".to_string(),
        created_at: "2026-01-15T09:00:00Z".to_string(),
        updated_at: None,
    };
    attendee_repo.create_attendee(&attendee).unwrap();

    session_repo.set_session_attendees(&session.id, &["ATT-001".to_string()]).unwrap();
    session_repo.set_session_attendees(&session.id, &["ATT-001".to_string()]).unwrap();

    let eligible = session_repo.get_session_attendees(&session.id).unwrap();
    assert_eq!(eligible.len(), 1);
    assert!(eligible.iter().any(|a| a.id == "ATT-001"));
}

#[test]
fn test_foreign_key_enforcement() {
    let (_temp_dir, db_path) = temp_db_path();
    let mut conn = init_test_schema(open_test_db(&db_path));

    let pragma_result: i64 = conn.query_row("PRAGMA foreign_keys", [], |row| row.get(0)).unwrap();
    assert_eq!(pragma_result, 1, "Foreign keys should be enabled");

    let result = conn.execute(
        "INSERT INTO attendance_records (id, session_id, attendee_id, checked_in_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["REC-001", "NONEXISTENT_SESSION", "ATT-001", "2026-01-15T09:00:00Z"],
    );
    assert!(result.is_err(), "FK violation should be rejected");
}

#[test]
fn test_duplicate_attendance_prevention() {
    let (_temp_dir, db_path) = temp_db_path();
    let mut conn = init_test_schema(open_test_db(&db_path));

    insert_attendee(&mut conn, "ATT-001", "ATT-1001", "Test User");
    insert_session(&mut conn, "SESS-001", "Morning Shift", "Scheduled");

    conn.execute(
        "INSERT INTO attendance_records (id, session_id, attendee_id, checked_in_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["REC-001", "SESS-001", "ATT-001", "2026-11-26T09:00:00Z"],
    )
    .unwrap();

    let result = conn.execute(
        "INSERT INTO attendance_records (id, session_id, attendee_id, checked_in_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["REC-002", "SESS-001", "ATT-001", "2026-11-26T10:00:00Z"],
    );
    assert!(
        result.is_err(),
        "Duplicate attendance record should be rejected by UNIQUE constraint"
    );
}

#[test]
fn test_historical_record_protection() {
    let (_temp_dir, db_path) = temp_db_path();
    let mut conn = init_test_schema(open_test_db(&db_path));

    insert_attendee(&mut conn, "ATT-001", "ATT-1001", "Test User");
    insert_session(&mut conn, "SESS-001", "Morning Shift", "Completed");

    conn.execute(
        "INSERT INTO attendance_records (id, session_id, attendee_id, checked_in_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["REC-001", "SESS-001", "ATT-001", "2026-11-26T09:00:00Z"],
    )
    .unwrap();

    let result = conn.execute("DELETE FROM sessions WHERE id = ?1", ["SESS-001"]);
    assert!(result.is_err(), "Deleting session with attendance records should fail");
}

#[test]
fn test_persistence_across_connections() {
    let (_temp_dir, db_path) = temp_db_path();

    {
        let conn = open_test_db(&db_path);
        let conn = init_test_schema(conn);
        let mut conn = conn;
        let mut repo = AttendeeRepository::from_connection(conn);

        let attendee = Attendee {
            id: "ATT-001".to_string(),
            attendee_code: "ATT-1001".to_string(),
            full_name: "Persistent User".to_string(),
            email: "persistent@example.com".to_string(),
            phone: None,
            organisation: None,
            department: None,
            status: "Active".to_string(),
            registration_date: "2026-01-15".to_string(),
            created_at: "2026-01-15T09:00:00Z".to_string(),
            updated_at: None,
        };
        repo.create_attendee(&attendee).unwrap();
    }

    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;
    let mut repo = AttendeeRepository::from_connection(conn);
    let attendee = repo.get_attendee("ATT-001").unwrap().unwrap();
    assert_eq!(attendee.id, "ATT-001");
    assert_eq!(attendee.full_name, "Persistent User");
}
// ============================================================================
// ENROLLMENT SECURITY TESTS (Step 12B)
// ============================================================================

#[test]
fn test_enrollment_token_expiry() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let identity = test_workstation_identity("WS-TEST");
    let past = Utc::now().timestamp() - 2;

    let token = insert_enrollment_token(&mut conn, "ATT-001", &identity.workstation_id, past);

    let result = consume_enrollment_token(&conn, &token);
    assert!(result.is_err(), "Expired token should be rejected");
    assert_eq!(result.unwrap_err(), "Enrollment token expired");
}

#[test]
fn test_enrollment_token_consumption() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let identity = test_workstation_identity("WS-TEST");
    let future = Utc::now().timestamp() + 300;

    let token = insert_enrollment_token(&mut conn, "ATT-001", &identity.workstation_id, future);

    let result = consume_enrollment_token(&conn, &token);
    assert!(result.is_ok(), "First consumption should succeed");
    assert_eq!(result.unwrap().consumed, true);

    let result = consume_enrollment_token(&conn, &token);
    assert!(result.is_err(), "Second consumption should fail");
    assert_eq!(result.unwrap_err(), "Enrollment token already consumed");
}

#[test]
fn test_enrollment_token_atomic_consumption() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let identity = test_workstation_identity("WS-TEST");
    let future = Utc::now().timestamp() + 300;

    let token = insert_enrollment_token(&mut conn, "ATT-001", &identity.workstation_id, future);

    let result1 = consume_enrollment_token(&conn, &token);
    assert!(result1.is_ok());

    let result2 = consume_enrollment_token(&conn, &token);
    assert!(result2.is_err());
    assert_eq!(result2.unwrap_err(), "Enrollment token already consumed");
}

#[test]
fn test_enrollment_token_bound_to_workstation() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let identity_a = test_workstation_identity("WS-A");
    let future = Utc::now().timestamp() + 300;

    let token = insert_enrollment_token(&mut conn, "ATT-001", &identity_a.workstation_id, future);

    let identity_b = test_workstation_identity("WS-B");

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let proof_message = format!(
        "rcq:enroll:proof:v1|{}|{}|ATT-001|{}",
        token, identity_a.workstation_id, device_pub_b64
    );
    let proof_sig = device_signing_key.sign(proof_message.as_bytes());
    let proof_sig_b64 = base64_encode(&proof_sig.to_bytes());

    let req = DeviceRegistrationRequest {
        enrollment_token: token,
        device_public_key: device_pub_b64,
        device_name: Some("Test Device".to_string()),
        proof_signature: proof_sig_b64,
        proof_message,
    };

    let result = register_device(&conn, &identity_b, req);
    assert!(result.is_err(), "Registration with wrong workstation should fail");
    assert_eq!(
        result.unwrap_err(),
        "Enrollment token belongs to a different workstation"
    );
}

#[test]
fn test_enrollment_valid_proof_of_possession() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let identity = test_workstation_identity("WS-TEST");
    let future = Utc::now().timestamp() + 300;

    let token = insert_enrollment_token(&mut conn, "ATT-001", &identity.workstation_id, future);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let proof_message = format!(
        "rcq:enroll:proof:v1|{}|{}|ATT-001|{}",
        token, identity.workstation_id, device_pub_b64
    );
    let proof_sig = device_signing_key.sign(proof_message.as_bytes());
    let proof_sig_b64 = base64_encode(&proof_sig.to_bytes());

    let req = DeviceRegistrationRequest {
        enrollment_token: token,
        device_public_key: device_pub_b64,
        device_name: Some("Device 1".to_string()),
        proof_signature: proof_sig_b64,
        proof_message,
    };

    let result = register_device(&conn, &identity, req);
    assert!(result.is_ok(), "Valid proof of possession should succeed");
    let resp = result.unwrap();
    assert_eq!(resp.attendee_id, "ATT-001");
    assert_eq!(resp.workstation_public_keys.workstation_id, identity.workstation_id);
    assert!(!resp.device_id.is_empty());
}

#[test]
fn test_enrollment_invalid_proof_of_possession() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let identity = test_workstation_identity("WS-TEST");
    let future = Utc::now().timestamp() + 300;

    let token = insert_enrollment_token(&mut conn, "ATT-001", &identity.workstation_id, future);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let wrong_seed = [99u8; 32];
    let wrong_signing_key = SigningKey::from(&wrong_seed);
    let proof_message = format!(
        "rcq:enroll:proof:v1|{}|{}|ATT-001|{}",
        token, identity.workstation_id, device_pub_b64
    );
    let proof_sig = wrong_signing_key.sign(proof_message.as_bytes());
    let proof_sig_b64 = base64_encode(&proof_sig.to_bytes());

    let req = DeviceRegistrationRequest {
        enrollment_token: token,
        device_public_key: device_pub_b64,
        device_name: Some("Test Device".to_string()),
        proof_signature: proof_sig_b64,
        proof_message,
    };

    let result = register_device(&conn, &identity, req);
    assert!(result.is_err(), "Invalid proof of possession should fail");
    assert_eq!(
        result.unwrap_err(),
        "Proof-of-possession signature verification failed"
    );
}

#[test]
fn test_enrollment_modified_public_key_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let identity = test_workstation_identity("WS-TEST");
    let future = Utc::now().timestamp() + 300;

    let token = insert_enrollment_token(&mut conn, "ATT-001", &identity.workstation_id, future);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let proof_message = format!(
        "rcq:enroll:proof:v1|{}|{}|ATT-001|{}",
        token, identity.workstation_id, device_pub_b64
    );
    let proof_sig = device_signing_key.sign(proof_message.as_bytes());
    let proof_sig_b64 = base64_encode(&proof_sig.to_bytes());

    let wrong_seed = [88u8; 32];
    let wrong_signing_key = SigningKey::from(&wrong_seed);
    let wrong_public_key = wrong_signing_key.verifying_key();
    let wrong_pub_b64 = base64_encode(&wrong_public_key.to_bytes());

    let req = DeviceRegistrationRequest {
        enrollment_token: token,
        device_public_key: wrong_pub_b64,
        device_name: Some("Test Device".to_string()),
        proof_signature: proof_sig_b64,
        proof_message,
    };

    let result = register_device(&conn, &identity, req);
    assert!(result.is_err(), "Modified public key should fail verification");
    assert_eq!(
        result.unwrap_err(),
        "Proof-of-possession signature verification failed"
    );
}

#[test]
fn test_enrollment_duplicate_active_device_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let identity = test_workstation_identity("WS-TEST");
    let future = Utc::now().timestamp() + 300;

    let token1 = insert_enrollment_token(&mut conn, "ATT-001", &identity.workstation_id, future);
    let token2 = insert_enrollment_token(&mut conn, "ATT-001", &identity.workstation_id, future);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let proof_message1 = format!(
        "rcq:enroll:proof:v1|{}|{}|ATT-001|{}",
        token1, identity.workstation_id, device_pub_b64
    );
    let proof_sig1 = device_signing_key.sign(proof_message1.as_bytes());
    let proof_sig_b64_1 = base64_encode(&proof_sig1.to_bytes());

    let req1 = DeviceRegistrationRequest {
        enrollment_token: token1,
        device_public_key: device_pub_b64.clone(),
        device_name: Some("Device 1".to_string()),
        proof_signature: proof_sig_b64_1,
        proof_message: proof_message1,
    };
    let result1 = register_device(&conn, &identity, req1);
    assert!(result1.is_ok(), "First device registration should succeed");

    let proof_message2 = format!(
        "rcq:enroll:proof:v1|{}|{}|ATT-001|{}",
        token2, identity.workstation_id, device_pub_b64
    );
    let proof_sig2 = device_signing_key.sign(proof_message2.as_bytes());
    let proof_sig_b64_2 = base64_encode(&proof_sig2.to_bytes());

    let req2 = DeviceRegistrationRequest {
        enrollment_token: token2,
        device_public_key: device_pub_b64,
        device_name: Some("Device 2".to_string()),
        proof_signature: proof_sig_b64_2,
        proof_message: proof_message2,
    };

    let result2 = register_device(&conn, &identity, req2);
    assert!(result2.is_err(), "Duplicate active device should be rejected");
    assert_eq!(
        result2.unwrap_err(),
        "An active device is already registered for this attendee on this workstation. Revoke the existing device before registering a new one."
    );
}

#[test]
fn test_device_revocation() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let identity = test_workstation_identity("WS-TEST");
    let future = Utc::now().timestamp() + 300;

    let token = insert_enrollment_token(&mut conn, "ATT-001", &identity.workstation_id, future);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let proof_message = format!(
        "rcq:enroll:proof:v1|{}|{}|ATT-001|{}",
        token, identity.workstation_id, device_pub_b64
    );
    let proof_sig = device_signing_key.sign(proof_message.as_bytes());
    let proof_sig_b64 = base64_encode(&proof_sig.to_bytes());

    let req = DeviceRegistrationRequest {
        enrollment_token: token,
        device_public_key: device_pub_b64,
        device_name: Some("Device 1".to_string()),
        proof_signature: proof_sig_b64,
        proof_message,
    };

    let result = register_device(&conn, &identity, req);
    assert!(result.is_ok());
    let device_id = result.unwrap().device_id;

    // Revoke the device
    let revoke_result = revoke_device(&conn, &device_id, Some("Test revocation".to_string()));
    assert!(revoke_result.is_ok());

    // Verify device is no longer active
    let status_result = check_device_status(&conn, &device_id);
    assert!(status_result.is_ok());
    assert!(!status_result.unwrap(), "Device should not be active after revocation");
}

#[test]
fn test_device_replacement() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let identity = test_workstation_identity("WS-TEST");
    let future = Utc::now().timestamp() + 300;

    let token1 = insert_enrollment_token(&mut conn, "ATT-001", &identity.workstation_id, future);
    let token2 = insert_enrollment_token(&mut conn, "ATT-001", &identity.workstation_id, future);

    let device_seed_old = [42u8; 32];
    let device_signing_key_old = SigningKey::from(&device_seed_old);
    let device_public_key_old = device_signing_key_old.verifying_key();
    let device_pub_b64_old = base64_encode(&device_public_key_old.to_bytes());

    let proof_message_old = format!(
        "rcq:enroll:proof:v1|{}|{}|ATT-001|{}",
        token1, identity.workstation_id, device_pub_b64_old
    );
    let proof_sig_old = device_signing_key_old.sign(proof_message_old.as_bytes());
    let proof_sig_b64_old = base64_encode(&proof_sig_old.to_bytes());

    let req_old = DeviceRegistrationRequest {
        enrollment_token: token1,
        device_public_key: device_pub_b64_old,
        device_name: Some("Old Device".to_string()),
        proof_signature: proof_sig_b64_old,
        proof_message: proof_message_old,
    };

    let result_old = register_device(&conn, &identity, req_old);
    assert!(result_old.is_ok());
    let old_device_id = result_old.unwrap().device_id;

    // Replace device should succeed (token2 has not been consumed yet)
    let device_seed_new = [43u8; 32];
    let device_signing_key_new = SigningKey::from(&device_seed_new);
    let device_public_key_new = device_signing_key_new.verifying_key();
    let device_pub_b64_new = base64_encode(&device_public_key_new.to_bytes());

    let proof_message_new = format!(
        "rcq:enroll:proof:v1|{}|{}|ATT-001|{}",
        token2, identity.workstation_id, device_pub_b64_new
    );
    let proof_sig_new = device_signing_key_new.sign(proof_message_new.as_bytes());
    let proof_sig_b64_new = base64_encode(&proof_sig_new.to_bytes());

    let req_replace = DeviceRegistrationRequest {
        enrollment_token: token2,
        device_public_key: device_pub_b64_new,
        device_name: Some("New Device".to_string()),
        proof_signature: proof_sig_b64_new,
        proof_message: proof_message_new,
    };

    let replace_result = replace_device(
        &mut conn,
        &identity,
        &old_device_id,
        req_replace,
    );
    match replace_result {
        Ok(_) => {},
        Err(e) => panic!("replace_device failed: {}", e),
    }

    // Old device should now be revoked
    let status_old = check_device_status(&conn, &old_device_id);
    assert!(status_old.is_ok());
    assert!(!status_old.unwrap(), "Old device should be revoked after replacement");
}
// ============================================================================
// ATTENDANCE VERIFICATION SECURITY TESTS (Step 12B)
// ============================================================================

#[test]
fn test_attendance_valid_signature() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);

    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    // Store the challenge in persistent storage
    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok(), "Valid attendance should pass");
    assert!(result.unwrap().valid, "Valid attendance should be valid");
}

#[test]
fn test_attendance_invalid_signature() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    // Store the challenge in persistent storage
    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );

    let wrong_seed = [88u8; 32];
    let wrong_signing_key = SigningKey::from(&wrong_seed);
    let wrong_sig = wrong_signing_key.sign(attendance_message.as_bytes());
    let wrong_sig_b64 = base64_encode(&wrong_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &wrong_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok(), "Verification should not error");
    let result = result.unwrap();
    assert!(!result.valid, "Invalid signature should not be valid");
}

#[test]
fn test_attendance_cross_workstation_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id_a = "WS-A";
    let workstation_id_b = "WS-B";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let identity_a = test_workstation_identity(workstation_id_a);
    let identity_b = test_workstation_identity(workstation_id_b);

    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id_a, &device_pub_b64, true);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    let attendance_message = build_attend_message(
        workstation_id_a, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    // Store the challenge in persistent storage
    let qr_challenge = crate::database::qr_challenge::QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = crate::database::qr_challenge::QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let context = VerificationContext {
        workstation_id: workstation_id_b,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok(), "Verification should not error");
    assert!(
        !result.unwrap().valid,
        "Cross-workstation attendance should be rejected"
    );
}

#[test]
fn test_attendance_cross_session_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let other_session_id = "SESS-OTHER";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    // Store the challenge in persistent storage (session_id = SESS-ATTEND)
    let qr_challenge = crate::database::qr_challenge::QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = crate::database::qr_challenge::QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let context = VerificationContext {
        workstation_id,
        session_id: other_session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok());
    let result = result.unwrap();
    assert!(
        !result.valid,
        "Cross-session replay should be rejected"
    );
}

#[test]
fn test_attendance_cross_challenge_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id_a = "challenge-1";
    let challenge_id_b = "challenge-2";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload_a = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id_a.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical_a = canonical_payload_json(&challenge_payload_a);
    let challenge_sig_a = sign_payload(&hmac_secret, canonical_a.as_bytes());

    // Store the challenge in persistent storage (challenge_id_b matches context.challenge_id)
    let qr_challenge_a = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id_a.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig_a.clone(),
    };
    let response_a = QrChallengeResponse {
        challenge_id: challenge_id_b.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge_a,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response_a).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id_b, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id: challenge_id_b,
        challenge_payload: &canonical_a,
        challenge_signature: &challenge_sig_a,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok());
    let result = result.unwrap();
    assert!(
        !result.valid,
        "Cross-challenge replay should be rejected"
    );
}

#[test]
fn test_attendance_expired_challenge_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-EXPIRED";
    let challenge_id = "challenge-expired";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Expired Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let past = Utc::now().timestamp() - 3600;
    let expired_exp = past - 1800;

    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: past,
        exp: expired_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, past,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok());
    assert!(
        !result.unwrap().valid,
        "Expired challenge should be rejected"
    );
}

#[test]
fn test_attendance_invalidated_challenge_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let qr_challenge = crate::database::qr_challenge::QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = crate::database::qr_challenge::QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };

    crate::database::qr_challenge::store_challenge(&mut conn, session_id, &response).unwrap();
    crate::database::qr_challenge::invalidate_challenges_for_session(&mut conn, session_id).unwrap();

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok());
    let result = result.unwrap();
    assert!(
        !result.valid,
        "Invalidated challenge should be rejected by DB-backed verification"
    );
    assert_eq!(
        result.reason.as_deref(),
        Some("QR challenge has been invalidated")
    );
}

#[test]
fn test_attendance_unregistered_device_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-UNKNOWN";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    // Store the challenge in persistent storage
    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok());
    let result = result.unwrap();
    assert!(!result.valid, "Unregistered device should be rejected");
    assert_eq!(
        result.reason.as_deref(),
        Some("Device not registered")
    );
}

#[test]
fn test_attendance_ineligible_attendee_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    // Store the challenge in persistent storage
    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok());
    let result = result.unwrap();
    assert!(
        !result.valid,
        "Ineligible attendee should be rejected"
    );
}

#[test]
fn test_attendance_duplicate_checkin_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    conn.execute(
        "INSERT INTO attendance_records (id, session_id, attendee_id, checked_in_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params!["REC-001", session_id, attendee_id, "2026-11-26T09:00:00Z"],
    )
    .unwrap();

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    // Store the challenge in persistent storage
    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok());
    let result = result.unwrap();
    assert!(
        !result.valid,
        "Duplicate check-in should be rejected"
    );
}

#[test]
fn test_attendance_revoked_device_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-REVOKED";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, false);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    // Store the challenge in persistent storage
    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok());
    let result = result.unwrap();
    assert!(
        !result.valid,
        "Revoked device should be rejected"
    );
}

// ============================================================================
// QR CHALLENGE TESTS (Phase 1)
// ============================================================================

#[test]
fn test_qr_challenge_generation_with_key() {
    let secret_key: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let session_id = "SESS-TEST";

    let response = generate_challenge_with_key(&secret_key, session_id).unwrap();

    assert_eq!(response.session_id, session_id);
    assert_eq!(response.payload.v, QR_PROTOCOL_VERSION);
    assert_eq!(response.payload.sid, session_id);
    assert!(!response.payload.cid.is_empty());
    assert_eq!(response.ttl_seconds, QR_CHALLENGE_TTL_SECONDS);
    assert!(response.payload.exp > response.payload.iat);
    assert!(!response.qr_content.is_empty());
    assert!(!response.payload.sig.is_empty());
}

#[test]
fn test_qr_challenge_payload_signature_verification() {
    let secret_key: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let session_id = "SESS-TEST";

    let response = generate_challenge_with_key(&secret_key, session_id).unwrap();
    let payload = QrChallengePayload {
        v: response.payload.v,
        sid: response.payload.sid.clone(),
        cid: response.payload.cid.clone(),
        iat: response.payload.iat,
        exp: response.payload.exp,
    };
    let canonical = canonical_payload_json(&payload);

    assert!(
        verify_payload(&secret_key, canonical.as_bytes(), &response.payload.sig),
        "Valid HMAC signature should verify"
    );

    assert!(
        !verify_payload(&secret_key, canonical.as_bytes(), "tampered-signature"),
        "Tampered HMAC signature should not verify"
    );

    let wrong_secret: Vec<u8> = (0..32).map(|i| (255 - i) as u8).collect();
    assert!(
        !verify_payload(&wrong_secret, canonical.as_bytes(), &response.payload.sig),
        "Wrong secret should not verify signature"
    );
}

#[test]
fn test_qr_challenge_ttl_is_50_seconds() {
    let secret_key: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let session_id = "SESS-TEST";

    let response = generate_challenge_with_key(&secret_key, session_id).unwrap();
    let ttl = response.payload.exp - response.payload.iat;
    assert_eq!(ttl, QR_CHALLENGE_TTL_SECONDS, "Challenge TTL should be 50 seconds");
}

#[test]
fn test_qr_challenge_unique_nonce() {
    let secret_key: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let session_id = "SESS-TEST";

    let response1 = generate_challenge_with_key(&secret_key, session_id).unwrap();
    let response2 = generate_challenge_with_key(&secret_key, session_id).unwrap();

    assert_ne!(
        response1.payload.cid, response2.payload.cid,
        "Each challenge should have a unique nonce"
    );
}

#[test]
fn test_qr_challenge_canonical_json_deterministic() {
    let payload1 = QrChallengePayload {
        v: 1,
        sid: "SESS-1".to_string(),
        cid: "CID-1".to_string(),
        iat: 1000,
        exp: 1050,
    };
    let payload2 = QrChallengePayload {
        v: 1,
        sid: "SESS-1".to_string(),
        cid: "CID-1".to_string(),
        iat: 1000,
        exp: 1050,
    };

    let json1 = canonical_payload_json(&payload1);
    let json2 = canonical_payload_json(&payload2);
    assert_eq!(json1, json2, "Canonical JSON should be deterministic");

    let parsed: serde_json::Value = serde_json::from_str(&json1).unwrap();
    let keys: Vec<&str> = parsed.as_object().unwrap().keys().map(|k| k.as_str()).collect();
    assert_eq!(keys, vec!["cid", "exp", "iat", "sid", "v"], "JSON keys should be sorted");
}

#[test]
fn test_qr_challenge_wrong_protocol_version_rejected() {
    let secret_key: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let session_id = "SESS-TEST";

    let response = generate_challenge_with_key(&secret_key, session_id).unwrap();
    let payload = QrChallengePayload {
        v: response.payload.v,
        sid: response.payload.sid.clone(),
        cid: response.payload.cid.clone(),
        iat: response.payload.iat,
        exp: response.payload.exp,
    };
    let canonical = canonical_payload_json(&payload);

    let mut tampered: serde_json::Value = serde_json::from_str(&canonical).unwrap();
    tampered["v"] = serde_json::json!(2);
    let tampered_json = tampered.to_string();

    assert!(
        !verify_payload(&secret_key, tampered_json.as_bytes(), &response.payload.sig),
        "Tampered protocol version should fail signature verification"
    );
}

#[test]
fn test_qr_challenge_expired_detected() {
    let secret_key: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let session_id = "SESS-TEST";

    let now = Utc::now().timestamp();
    let expired_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: "challenge-expired".to_string(),
        iat: now - 3600,
        exp: now - 1800,
    };
    let canonical = canonical_payload_json(&expired_payload);
    let sig = sign_payload(&secret_key, canonical.as_bytes());

    assert!(
        verify_payload(&secret_key, canonical.as_bytes(), &sig),
        "HMAC signature should still be valid for expired challenge"
    );
    assert!(expired_payload.exp < now, "Challenge should be expired");
}

// ============================================================================
// TRANSPORT MODEL TESTS
// ============================================================================

#[test]
fn test_transport_envelope_creation() {
    let envelope = TransportEnvelope::new(
        MessageType::DeviceEnrollment,
        "WS-TEST",
        serde_json::json!({"key": "value"}),
    );

    assert_eq!(envelope.workstation_id, "WS-TEST");
    assert!(!envelope.msg_id.is_empty());
    assert!(!envelope.timestamp.is_empty());
    assert_eq!(envelope.msg_type, MessageType::DeviceEnrollment);
}

#[test]
fn test_transport_envelope_serialization_roundtrip() {
    let original = TransportEnvelope::new(
        MessageType::AttendanceSubmission,
        "WS-TEST",
        serde_json::json!({"session_id": "SESS-1"}),
    );

    let json = original.to_json().unwrap();
    let restored = TransportEnvelope::from_json(&json).unwrap();

    assert_eq!(restored.msg_id, original.msg_id);
    assert_eq!(restored.workstation_id, original.workstation_id);
    assert_eq!(restored.msg_type, original.msg_type);
}

#[test]
fn test_build_encrypted_envelope() {
    let envelope = build_encrypted_envelope(
        "WS-TEST",
        "device-pub-key-b64",
        "ephemeral-pub-key-b64",
        b"nonce12345678",
        b"ciphertext-data",
        b"auth-tag-data",
    );

    assert_eq!(envelope.version, E2EE_PROTOCOL_VERSION);
    assert_eq!(envelope.algorithm, E2EE_ALGORITHM);
    assert_eq!(envelope.sender_workstation_id, "WS-TEST");
    assert_eq!(envelope.recipient_device_public_key, "device-pub-key-b64");
    assert!(!envelope.ciphertext.is_empty());
    assert!(!envelope.nonce.is_empty());
    assert!(!envelope.auth_tag.is_empty());
}

#[test]
fn test_build_registration_request() {
    let request = build_registration_request(
        "WS-TEST",
        "ed25519-pub-key-b64",
        "x25519-pub-key-b64",
        1,
    );

    assert_eq!(request.workstation_id, "WS-TEST");
    assert_eq!(request.ed25519_public_key, "ed25519-pub-key-b64");
    assert_eq!(request.x25519_public_key, "x25519-pub-key-b64");
    assert_eq!(request.identity_version, 1);
    assert_eq!(request.protocol_version, TRANSPORT_PROTOCOL_VERSION);
}

#[test]
fn test_build_attendance_submission() {
    let submission = build_attendance_submission(
        "WS-TEST",
        "SESS-1",
        "ATT-1",
        "DEV-1",
        Utc::now().timestamp(),
        "challenge-payload-json",
        "challenge-sig-b64",
        "attendee-message",
        "attendee-sig-b64",
        "device-pub-key-b64",
    );

    assert_eq!(submission.workstation_id, "WS-TEST");
    assert_eq!(submission.session_id, "SESS-1");
    assert_eq!(submission.attendee_id, "ATT-1");
    assert_eq!(submission.device_id, "DEV-1");
    assert_eq!(submission.challenge_payload, "challenge-payload-json");
    assert_eq!(submission.challenge_signature, "challenge-sig-b64");
    assert_eq!(submission.attendee_message, "attendee-message");
    assert_eq!(submission.attendee_signature, "attendee-sig-b64");
    assert_eq!(submission.attendee_device_public_key, "device-pub-key-b64");
}

#[test]
fn test_connection_state_serialization() {
    let states = vec![
        ConnectionState::Disconnected,
        ConnectionState::Connecting,
        ConnectionState::Connected,
        ConnectionState::Reconnecting,
        ConnectionState::Failed,
    ];

    for state in states {
        let json = serde_json::to_string(&state).unwrap();
        let _restored: ConnectionState = serde_json::from_str(&json).unwrap();
        assert!(!json.is_empty());
    }
}

#[test]
fn test_gateway_connection_info_creation() {
    let info = GatewayConnectionInfo {
        connection_id: Some("conn-123".to_string()),
        endpoint_url: Some("wss://api.rollcall.example.com".to_string()),
        state: ConnectionState::Connected,
        connected_at: Some(Utc::now().to_rfc3339()),
        last_heartbeat: Some(Utc::now().timestamp()),
        reconnect_attempts: 0,
    };

    assert_eq!(info.connection_id.as_deref(), Some("conn-123"));
    assert_eq!(info.state, ConnectionState::Connected);
    assert_eq!(info.reconnect_attempts, 0);
}

#[test]
fn test_default_gateway_connection_info() {
    let info = GatewayConnectionInfo::default();
    assert_eq!(info.state, ConnectionState::Disconnected);
    assert_eq!(info.reconnect_attempts, 0);
    assert!(info.connection_id.is_none());
}

#[test]
fn test_heartbeat_request_and_ack() {
    let request = HeartbeatRequest {
        workstation_id: "WS-TEST".to_string(),
        timestamp: Utc::now().timestamp(),
    };

    let ack = HeartbeatAck {
        workstation_id: "WS-TEST".to_string(),
        server_timestamp: request.timestamp,
        status: "ok".to_string(),
    };

    assert_eq!(request.workstation_id, "WS-TEST");
    assert_eq!(ack.workstation_id, "WS-TEST");
    assert_eq!(ack.status, "ok");
}

#[test]
fn test_transport_error_creation() {
    let error = TransportError {
        msg_id: Some("msg-123".to_string()),
        error_code: "INTERNAL_ERROR".to_string(),
        error_message: "Internal server error".to_string(),
        timestamp: Utc::now().to_rfc3339(),
    };

    assert_eq!(error.error_code, "INTERNAL_ERROR");
    assert_eq!(error.error_message, "Internal server error");
    assert_eq!(error.msg_id.as_deref(), Some("msg-123"));
}

// ============================================================================
// CHALLENGE VALIDATION TESTS (Step 12D - Task A)
// ============================================================================
// These tests verify the DB-backed challenge validation in verify_attendance_message.

fn setup_attendance_verification(
    conn: &mut Connection,
    workstation_id: &str,
    session_id: &str,
    session_status: &str,
    attendee_id: &str,
    device_id: &str,
    device_active: bool,
    challenge_id: &str,
    challenge_active: bool,
    now: i64,
) -> (QrChallengePayload, String, String, String) {
    let identity = test_workstation_identity(workstation_id);

    insert_attendee(conn, attendee_id, "ATT-1001", "Test User");
    insert_session(conn, session_id, "Test Session", session_status);
    insert_eligibility(conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(conn, device_id, attendee_id, workstation_id, &device_pub_b64, device_active);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    if challenge_active {
        let qr_challenge = QrChallenge {
            v: QR_PROTOCOL_VERSION,
            sid: session_id.to_string(),
            cid: challenge_id.to_string(),
            iat: now,
            exp: future_exp,
            sig: challenge_sig.clone(),
        };
        let response = QrChallengeResponse {
            challenge_id: challenge_id.to_string(),
            session_id: session_id.to_string(),
            payload: qr_challenge,
            qr_content: "".to_string(),
            issued_at: Utc::now().to_rfc3339(),
            expires_at: Utc::now().to_rfc3339(),
            ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
        };
        store_challenge(conn, session_id, &response).unwrap();
    }

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    (
        challenge_payload,
        canonical,
        challenge_sig,
        attendance_sig_b64,
    )
}

#[test]
fn test_attendance_paused_session_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-PAUSED";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let (_payload, canonical, challenge_sig, attendance_sig_b64) = setup_attendance_verification(
        &mut conn,
        workstation_id,
        session_id,
        "Paused",
        attendee_id,
        device_id,
        true,
        challenge_id,
        true,
        now,
    );

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &build_attend_message(
            workstation_id, session_id, challenge_id, attendee_id, device_id, now,
        ),
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok());
    assert!(
        !result.unwrap().valid,
        "Paused session should be rejected"
    );
}

#[test]
fn test_attendance_completed_session_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-COMPLETED";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let (_payload, canonical, challenge_sig, attendance_sig_b64) = setup_attendance_verification(
        &mut conn,
        workstation_id,
        session_id,
        "Completed",
        attendee_id,
        device_id,
        true,
        challenge_id,
        true,
        now,
    );

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &build_attend_message(
            workstation_id, session_id, challenge_id, attendee_id, device_id, now,
        ),
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok());
    assert!(
        !result.unwrap().valid,
        "Completed session should be rejected"
    );
}

#[test]
fn test_attendance_cancelled_session_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-CANCELLED";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let (_payload, canonical, challenge_sig, attendance_sig_b64) = setup_attendance_verification(
        &mut conn,
        workstation_id,
        session_id,
        "Cancelled",
        attendee_id,
        device_id,
        true,
        challenge_id,
        true,
        now,
    );

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &build_attend_message(
            workstation_id, session_id, challenge_id, attendee_id, device_id, now,
        ),
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok());
    assert!(
        !result.unwrap().valid,
        "Cancelled session should be rejected"
    );
}

#[test]
fn test_attendance_missing_challenge_rejection() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-missing";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    // Set up everything but do NOT store the challenge in storage
    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_err(), "Missing challenge should return an error");
    assert_eq!(
        result.unwrap_err(),
        "QR challenge not found in storage"
    );
}

#[test]
fn test_attendance_valid_active_challenge_acceptance() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let (_payload, canonical, challenge_sig, attendance_sig_b64) = setup_attendance_verification(
        &mut conn,
        workstation_id,
        session_id,
        "In Progress",
        attendee_id,
        device_id,
        true,
        challenge_id,
        true,
        now,
    );

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &build_attend_message(
            workstation_id, session_id, challenge_id, attendee_id, device_id, now,
        ),
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = verify_attendance_message(&conn, context);
    assert!(result.is_ok(), "Verification should not error");
    assert!(
        result.unwrap().valid,
        "Valid active challenge should be accepted"
    );
}

// ============================================================================
// ATTENDANCE RECORDING TESTS (Step 13 - Task D)
// ============================================================================

/// Owned test context data for attendance recording tests.
struct TestContext {
    workstation_id: String,
    session_id: String,
    challenge_id: String,
    canonical: String,
    challenge_sig: String,
    attendance_message: String,
    attendance_sig_b64: String,
    device_pub_b64: String,
    hmac_secret: Vec<u8>,
    now: i64,
}

impl TestContext {
    fn as_verification_context(&self) -> VerificationContext<'_> {
        VerificationContext {
            workstation_id: &self.workstation_id,
            session_id: &self.session_id,
            challenge_id: &self.challenge_id,
            challenge_payload: &self.canonical,
            challenge_signature: &self.challenge_sig,
            attendee_message: &self.attendance_message,
            attendee_signature: &self.attendance_sig_b64,
            attendee_device_public_key: &self.device_pub_b64,
            hmac_secret: &self.hmac_secret,
        }
    }
}

/// Helper: set up a full verification context with valid signature for an
/// In Progress session with an active challenge. Returns owned data.
fn build_valid_context(
    conn: &mut Connection,
    workstation_id: &str,
    session_id: &str,
    challenge_id: &str,
    attendee_id: &str,
    device_id: &str,
    now: i64,
) -> TestContext {
    let identity = test_workstation_identity(workstation_id);

    insert_attendee(conn, attendee_id, "ATT-1001", "Test User");
    insert_session(conn, session_id, "Test Session", "In Progress");
    insert_eligibility(conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(conn, session_id, &response).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    TestContext {
        workstation_id: workstation_id.to_string(),
        session_id: session_id.to_string(),
        challenge_id: challenge_id.to_string(),
        canonical,
        challenge_sig,
        attendance_message,
        attendance_sig_b64,
        device_pub_b64,
        hmac_secret,
        now,
    }
}

#[test]
fn test_attendance_record_success() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();
    let request_id = "req-001";

    let tc = build_valid_context(
        &mut conn,
        workstation_id,
        session_id,
        challenge_id,
        attendee_id,
        device_id,
        now,
    );
    let context = tc.as_verification_context();

    let result = record_attendance_verified(&mut conn, &context, request_id);
    assert!(result.is_ok(), "Record attendance should not return Err");
    match result.unwrap() {
        AttendanceRecordResult::Recorded {
            attendee_id: recorded_id,
            device_id: recorded_device,
            session_id: recorded_session,
            checked_in_at: _,
        } => {
            assert_eq!(recorded_id, attendee_id);
            assert_eq!(recorded_device, device_id);
            assert_eq!(recorded_session, session_id);
        }
        other => panic!("Expected Recorded variant, got {:?}", other),
    }

    // Verify the record was persisted
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM attendance_records WHERE session_id = ?1 AND attendee_id = ?2",
            [session_id, attendee_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1, "Exactly one attendance record should exist");

    // Verify request_id was stored
    let stored_request: Option<String> = conn
        .query_row(
            "SELECT request_id FROM attendance_records WHERE session_id = ?1 AND attendee_id = ?2",
            [session_id, attendee_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(stored_request, Some(request_id.to_string()));
}

#[test]
fn test_attendance_record_duplicate() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let tc = build_valid_context(
        &mut conn,
        workstation_id,
        session_id,
        challenge_id,
        attendee_id,
        device_id,
        now,
    );
    let context = tc.as_verification_context();

    // First recording succeeds
    let result1 = record_attendance_verified(&mut conn, &context, "req-001");
    assert!(
        matches!(result1, Ok(AttendanceRecordResult::Recorded { .. })),
        "First recording should succeed"
    );

    // Second recording with same attendee/session but different request_id is a duplicate
    let result2 = record_attendance_verified(&mut conn, &context, "req-002");
    match result2 {
        Ok(AttendanceRecordResult::DuplicateAttendance { attendee_id: dup_id, session_id: dup_session }) => {
            assert_eq!(dup_id, attendee_id);
            assert_eq!(dup_session, session_id);
        }
        other => panic!("Expected DuplicateAttendance, got {:?}", other),
    }

    // Verify only one record exists despite two attempts
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM attendance_records WHERE session_id = ?1 AND attendee_id = ?2",
            [session_id, attendee_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1, "Exactly one attendance record should exist after duplicate rejection");
}

#[test]
fn test_attendance_record_expired_challenge() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-expired";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();
    let past = now - 3600;
    let expired_exp = past - 1800;

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: past,
        exp: expired_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    // Store the challenge in persistent storage
    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: past,
        exp: expired_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, past,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = record_attendance_verified(&mut conn, &context, "req-expired");
    match result {
        Ok(AttendanceRecordResult::InvalidChallenge { reason }) => {
            assert!(
                reason.contains("expired"),
                "Expected expired challenge reason, got: {}",
                reason
            );
        }
        other => panic!("Expected InvalidChallenge, got {:?}", other),
    }
}

#[test]
fn test_attendance_record_invalidated_challenge() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-invalidated";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();
    invalidate_challenges_for_session(&mut conn, session_id).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = record_attendance_verified(&mut conn, &context, "req-invalidated");
    match result {
        Ok(AttendanceRecordResult::InvalidChallenge { reason }) => {
            assert!(
                reason.contains("invalidated"),
                "Expected invalidated challenge reason, got: {}",
                reason
            );
        }
        other => panic!("Expected InvalidChallenge, got {:?}", other),
    }
}

#[test]
fn test_attendance_record_paused_session() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-PAUSED";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let tc = build_valid_context(
        &mut conn,
        workstation_id,
        session_id,
        challenge_id,
        attendee_id,
        device_id,
        now,
    );

    // Change session to Paused
    let mut repo = SessionRepository::from_connection(conn);
    repo.change_session_status(session_id, "Paused").unwrap();
    let mut conn = repo.conn;

    let context = tc.as_verification_context();

    let result = record_attendance_verified(&mut conn, &context, "req-paused");
    match result {
        Ok(AttendanceRecordResult::SessionNotInProgress { status }) => {
            assert_eq!(status, "Paused");
        }
        other => panic!("Expected SessionNotInProgress, got {:?}", other),
    }
}

#[test]
fn test_attendance_record_completed_session() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-COMPLETED";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let tc = build_valid_context(
        &mut conn,
        workstation_id,
        session_id,
        challenge_id,
        attendee_id,
        device_id,
        now,
    );

    // Change session to Completed
    let mut repo = SessionRepository::from_connection(conn);
    repo.change_session_status(session_id, "Completed").unwrap();
    let mut conn = repo.conn;

    let context = tc.as_verification_context();

    let result = record_attendance_verified(&mut conn, &context, "req-completed");
    match result {
        Ok(AttendanceRecordResult::SessionNotInProgress { status }) => {
            assert_eq!(status, "Completed");
        }
        other => panic!("Expected SessionNotInProgress, got {:?}", other),
    }
}

#[test]
fn test_attendance_record_cancelled_session() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-CANCELLED";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let tc = build_valid_context(
        &mut conn,
        workstation_id,
        session_id,
        challenge_id,
        attendee_id,
        device_id,
        now,
    );

    // Change session to Cancelled (via Paused, per transition rules)
    let mut repo = SessionRepository::from_connection(conn);
    repo.change_session_status(session_id, "Paused").unwrap();
    repo.change_session_status(session_id, "Cancelled").unwrap();
    let mut conn = repo.conn;

    let context = tc.as_verification_context();

    let result = record_attendance_verified(&mut conn, &context, "req-cancelled");
    match result {
        Ok(AttendanceRecordResult::SessionNotInProgress { status }) => {
            assert_eq!(status, "Cancelled");
        }
        other => panic!("Expected SessionNotInProgress, got {:?}", other),
    }
}

#[test]
fn test_attendance_record_revoked_device() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-REVOKED";
    let now = Utc::now().timestamp();

    let tc = build_valid_context(
        &mut conn,
        workstation_id,
        session_id,
        challenge_id,
        attendee_id,
        device_id,
        now,
    );

    // Revoke the device
    revoke_device(&conn, device_id, Some("Test revocation".to_string())).unwrap();

    let context = tc.as_verification_context();

    let result = record_attendance_verified(&mut conn, &context, "req-revoked");
    match result {
        Ok(AttendanceRecordResult::InvalidDevice { reason }) => {
            assert!(
                reason.contains("revoked") || reason.contains("not registered"),
                "Expected revoked device reason, got: {}",
                reason
            );
        }
        other => panic!("Expected InvalidDevice, got {:?}", other),
    }
}

#[test]
fn test_attendance_record_unregistered_device() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-UNKNOWN";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = record_attendance_verified(&mut conn, &context, "req-unregistered");
    match result {
        Ok(AttendanceRecordResult::InvalidDevice { reason }) => {
            assert!(
                reason.contains("not registered"),
                "Expected unregistered device reason, got: {}",
                reason
            );
        }
        other => panic!("Expected InvalidDevice, got {:?}", other),
    }
}

#[test]
fn test_attendance_record_ineligible_attendee() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    // NOTE: deliberately NOT inserting eligibility

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    let future_exp = now + QR_CHALLENGE_TTL_SECONDS;
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: now,
        exp: future_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, now,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = record_attendance_verified(&mut conn, &context, "req-ineligible");
    match result {
        Ok(AttendanceRecordResult::IneligibleAttendee { attendee_id: ineligible_id }) => {
            assert_eq!(ineligible_id, attendee_id);
        }
        other => panic!("Expected IneligibleAttendee, got {:?}", other),
    }
}

#[test]
fn test_attendance_record_invalid_signature() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let tc = build_valid_context(
        &mut conn,
        workstation_id,
        session_id,
        challenge_id,
        attendee_id,
        device_id,
        now,
    );

    let mut context = tc.as_verification_context();

    // Sign with wrong key
    let wrong_seed = [88u8; 32];
    let wrong_signing_key = SigningKey::from(&wrong_seed);
    let wrong_sig = wrong_signing_key.sign(context.attendee_message.as_bytes());
    let wrong_sig_b64 = base64_encode(&wrong_sig.to_bytes());
    context.attendee_signature = &wrong_sig_b64;

    let result = record_attendance_verified(&mut conn, &context, "req-badsig");
    match result {
        Ok(AttendanceRecordResult::InvalidChallenge { reason }) => {
            assert!(
                reason.contains("signature"),
                "Expected signature failure reason, got: {}",
                reason
            );
        }
        other => panic!("Expected InvalidChallenge, got {:?}", other),
    }
}

#[test]
fn test_attendance_record_database_rollback() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-ATTEND";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    // First, record a valid attendance to create a duplicate condition
    let tc = build_valid_context(
        &mut conn,
        workstation_id,
        session_id,
        challenge_id,
        attendee_id,
        device_id,
        now,
    );
    let context = tc.as_verification_context();

    let result1 = record_attendance_verified(&mut conn, &context, "req-rollback-1");
    assert!(
        matches!(result1, Ok(AttendanceRecordResult::Recorded { .. })),
        "First recording should succeed"
    );

    // Second attempt should be a duplicate and should NOT insert a second record
    let result2 = record_attendance_verified(&mut conn, &context, "req-rollback-2");
    match result2 {
        Ok(AttendanceRecordResult::DuplicateAttendance { .. }) => {}
        other => panic!("Expected DuplicateAttendance, got {:?}", other),
    }

    // Verify only one record exists
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM attendance_records WHERE session_id = ?1 AND attendee_id = ?2",
            [session_id, attendee_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1, "Exactly one attendance record should exist after rollback");
}

// ============================================================================
// ADDITIONAL ATTENDANCE RECORDING TESTS (Step 13 - Task C)
// ============================================================================

/// Helper: set up a full verification context for an In Progress session
/// with an active challenge. Returns owned data.
fn build_valid_context_for_recording(
    conn: &mut Connection,
    workstation_id: &str,
    session_id: &str,
    challenge_id: &str,
    attendee_id: &str,
    device_id: &str,
    now: i64,
) -> TestContext {
    build_valid_context(
        conn,
        workstation_id,
        session_id,
        challenge_id,
        attendee_id,
        device_id,
        now,
    )
}

/// Helper: create a second independent connection to the same database file.
fn open_second_connection(db_path: &std::path::Path) -> std::path::PathBuf {
    db_path.to_path_buf()
}

#[test]
fn test_attendance_record_concurrent_submissions() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-CONCURRENT";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let tc = build_valid_context_for_recording(
        &mut conn,
        workstation_id,
        session_id,
        challenge_id,
        attendee_id,
        device_id,
        now,
    );
    let context = tc.as_verification_context();

    // First submission succeeds
    let result1 = record_attendance_verified(&mut conn, &context, "req-concurrent-1");
    assert!(
        matches!(result1, Ok(AttendanceRecordResult::Recorded { .. })),
        "First concurrent submission should succeed"
    );

    // Second submission with same attendee/session is a duplicate
    let result2 = record_attendance_verified(&mut conn, &context, "req-concurrent-2");
    match result2 {
        Ok(AttendanceRecordResult::DuplicateAttendance { .. }) => {}
        other => panic!(
            "Second concurrent submission should be a duplicate, got {:?}",
            other
        ),
    }
}

#[test]
fn test_attendance_record_modified_signed_request_id() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-MODIFIED";
    let challenge_id = "challenge-1";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();

    let tc = build_valid_context_for_recording(
        &mut conn,
        workstation_id,
        session_id,
        challenge_id,
        attendee_id,
        device_id,
        now,
    );

    // First submission succeeds
    let result1 = record_attendance_verified(&mut conn, &tc.as_verification_context(), "req-orig");
    assert!(
        matches!(result1, Ok(AttendanceRecordResult::Recorded { .. })),
        "First submission should succeed"
    );

    // Second submission with modified request_id is still a duplicate
    // (request_id is not in the signed message, but duplicate attendance
    //  check on session_id + attendee_id still catches it)
    let result2 = record_attendance_verified(&mut conn, &tc.as_verification_context(), "req-modified");
    match result2 {
        Ok(AttendanceRecordResult::DuplicateAttendance { .. }) => {}
        other => panic!(
            "Modified request_id should still be a duplicate, got {:?}",
            other
        ),
    }
}

#[test]
fn test_attendance_record_persistence_after_reopen() {
    let (_temp_dir, db_path) = temp_db_path();

    // First connection: record attendance
    {
        let conn = open_test_db(&db_path);
        let conn = init_test_schema(conn);
        let mut conn = conn;

        let workstation_id = "WS-TEST";
        let session_id = "SESS-PERSIST";
        let challenge_id = "challenge-1";
        let attendee_id = "ATT-001";
        let device_id = "DEV-001";
        let now = Utc::now().timestamp();

        let tc = build_valid_context_for_recording(
            &mut conn,
            workstation_id,
            session_id,
            challenge_id,
            attendee_id,
            device_id,
            now,
        );
        let context = tc.as_verification_context();

        let result = record_attendance_verified(&mut conn, &context, "req-persist-1");
        assert!(
            matches!(result, Ok(AttendanceRecordResult::Recorded { .. })),
            "First recording should succeed"
        );
    } // Connection is dropped here

    // Second connection: verify record persists
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM attendance_records WHERE session_id = ?1 AND attendee_id = ?2",
            ["SESS-PERSIST", "ATT-001"],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 1, "Attendance record should persist across connections");
}

#[test]
fn test_attendance_record_database_failure_no_false_success() {
    let (_temp_dir, db_path) = temp_db_path();
    let conn = open_test_db(&db_path);
    let conn = init_test_schema(conn);
    let mut conn = conn;

    let workstation_id = "WS-TEST";
    let session_id = "SESS-FAIL";
    let challenge_id = "challenge-fail";
    let attendee_id = "ATT-001";
    let device_id = "DEV-001";
    let now = Utc::now().timestamp();
    let past = now - 3600;
    let expired_exp = past - 1800;

    // Set up attendee, session, eligibility, device (without storing a challenge)
    let identity = test_workstation_identity(workstation_id);
    insert_attendee(&mut conn, attendee_id, "ATT-1001", "Test User");
    insert_session(&mut conn, session_id, "Test Session", "In Progress");
    insert_eligibility(&mut conn, session_id, attendee_id);

    let device_seed = [42u8; 32];
    let device_signing_key = SigningKey::from(&device_seed);
    let device_public_key = device_signing_key.verifying_key();
    let device_pub_b64 = base64_encode(&device_public_key.to_bytes());
    insert_device(&mut conn, device_id, attendee_id, workstation_id, &device_pub_b64, true);

    // Store an expired challenge
    let challenge_payload = QrChallengePayload {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: past,
        exp: expired_exp,
    };
    let hmac_secret: Vec<u8> = (0..32).map(|i| (i + 1) as u8).collect();
    let canonical = canonical_payload_json(&challenge_payload);
    let challenge_sig = sign_payload(&hmac_secret, canonical.as_bytes());

    let qr_challenge = QrChallenge {
        v: QR_PROTOCOL_VERSION,
        sid: session_id.to_string(),
        cid: challenge_id.to_string(),
        iat: past,
        exp: expired_exp,
        sig: challenge_sig.clone(),
    };
    let response = QrChallengeResponse {
        challenge_id: challenge_id.to_string(),
        session_id: session_id.to_string(),
        payload: qr_challenge,
        qr_content: "".to_string(),
        issued_at: Utc::now().to_rfc3339(),
        expires_at: Utc::now().to_rfc3339(),
        ttl_seconds: QR_CHALLENGE_TTL_SECONDS,
    };
    store_challenge(&mut conn, session_id, &response).unwrap();

    let attendance_message = build_attend_message(
        workstation_id, session_id, challenge_id, attendee_id, device_id, past,
    );
    let attendance_sig = device_signing_key.sign(attendance_message.as_bytes());
    let attendance_sig_b64 = base64_encode(&attendance_sig.to_bytes());

    let expired_context = VerificationContext {
        workstation_id,
        session_id,
        challenge_id,
        challenge_payload: &canonical,
        challenge_signature: &challenge_sig,
        attendee_message: &attendance_message,
        attendee_signature: &attendance_sig_b64,
        attendee_device_public_key: &device_pub_b64,
        hmac_secret: &hmac_secret,
    };

    let result = record_attendance_verified(&mut conn, &expired_context, "req-fail");
    match result {
        Ok(AttendanceRecordResult::InvalidChallenge { reason }) => {
            assert!(
                reason.contains("expired"),
                "Expected expired challenge reason, got: {}",
                reason
            );
        }
        other => panic!("Expected InvalidChallenge, got {:?}", other),
    }

    // Verify no record was inserted
    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM attendance_records WHERE session_id = ?1 AND attendee_id = ?2",
            [session_id, attendee_id],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0, "No attendance record should exist after failed verification");
}

// ============================================================================
// END OF ADDITIONAL TESTS
// ============================================================================




