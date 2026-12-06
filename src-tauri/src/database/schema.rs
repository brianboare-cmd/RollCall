use crate::database::connection::open_db;
use rusqlite::Connection;
use rusqlite::Result;

/// Current schema version. Increment this whenever the schema changes.
pub const SCHEMA_VERSION: i32 = 11;

/// Initializes the database schema. Creates the database file and runs all
/// pending migrations transactionally. Existing user data is preserved.
///
/// This is idempotent: calling it multiple times is safe.
pub fn init_schema(app_handle: &tauri::AppHandle) -> Result<SchemaInfo> {
    let mut conn = open_db(app_handle)?;

    // Ensure the schema version tracking table exists.
    conn.execute(
        "CREATE TABLE IF NOT EXISTS schema_version (
            version INTEGER PRIMARY KEY,
            applied_at TEXT NOT NULL
        )",
        [],
    )?;

    // Determine the current applied version.
    let current_version: i32 = conn
        .query_row("SELECT COALESCE(MAX(version), 0) FROM schema_version", [], |row| {
            row.get(0)
        })
        .unwrap_or(0);

    if current_version >= SCHEMA_VERSION {
        return Ok(SchemaInfo {
            initialized: true,
            version: current_version,
        });
    }

    // Run migrations up to the current version, each in its own transaction.
    if current_version < 1 {
        apply_migration_001(&mut conn)?;
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![1, chrono::Utc::now().to_rfc3339()],
        )?;
    }

    if current_version < 2 {
        apply_migration_002(&mut conn)?;
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![2, chrono::Utc::now().to_rfc3339()],
        )?;
    }

    if current_version < 3 {
        apply_migration_003(&mut conn)?;
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![3, chrono::Utc::now().to_rfc3339()],
        )?;
    }

    if current_version < 4 {
        apply_migration_004(&mut conn)?;
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![4, chrono::Utc::now().to_rfc3339()],
        )?;
    }

    if current_version < 5 {
        apply_migration_005(&mut conn)?;
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![5, chrono::Utc::now().to_rfc3339()],
        )?;
    }

    if current_version < 6 {
        apply_migration_006(&mut conn)?;
        conn.execute(
            "INSERT INTO schema_version (version, applied_at) VALUES (?1, ?2)",
            rusqlite::params![6, chrono::Utc::now().to_rfc3339()],
        )?;
    }

    if current_version < 7 {
        apply_migration_007(&mut conn)?;
    }

    if current_version < 8 {
        crate::database::sections::migrate(&mut conn)?;
    }

    if current_version < 9 {
        apply_migration_009(&mut conn)?;
    }

    if current_version < 10 {
        apply_migration_010(&mut conn)?;
    }
    if current_version < 11 {
        apply_migration_011(&mut conn)?;
    }

    Ok(SchemaInfo {
        initialized: true,
        version: SCHEMA_VERSION,
    })
}

/// Information about the current schema state.
#[derive(Debug, Clone, serde::Serialize)]
pub struct SchemaInfo {
    pub initialized: bool,
    pub version: i32,
}

/// Migration 001: Create the initial schema with all four core tables.
pub(crate) fn apply_migration_001(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;

    tx.execute_batch(
        // Attendees table
        "CREATE TABLE IF NOT EXISTS attendees (
            id TEXT PRIMARY KEY NOT NULL,
            full_name TEXT NOT NULL,
            email TEXT NOT NULL,
            phone TEXT,
            organisation TEXT,
            department TEXT,
            status TEXT NOT NULL DEFAULT 'Active',
            registration_date TEXT NOT NULL,
            created_at TEXT NOT NULL,
            updated_at TEXT
        );",
    )?;

    tx.execute_batch(
        // Sessions table
        "CREATE TABLE IF NOT EXISTS sessions (
            id TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL,
            description TEXT,
            date TEXT NOT NULL,
            start_time TEXT NOT NULL,
            end_time TEXT,
            location TEXT,
            status TEXT NOT NULL DEFAULT 'Scheduled',
            created_at TEXT NOT NULL,
            updated_at TEXT
        );",
    )?;

    tx.execute_batch(
        // Session eligibility: join table between sessions and attendees
        "CREATE TABLE IF NOT EXISTS session_eligibility (
            session_id TEXT NOT NULL,
            attendee_id TEXT NOT NULL,
            PRIMARY KEY (session_id, attendee_id),
            FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE,
            FOREIGN KEY (attendee_id) REFERENCES attendees(id) ON DELETE CASCADE
        );",
    )?;

    tx.execute_batch(
        // Attendance records: check-in/check-out records
        "CREATE TABLE IF NOT EXISTS attendance_records (
            id TEXT PRIMARY KEY NOT NULL,
            session_id TEXT NOT NULL,
            attendee_id TEXT NOT NULL,
            checked_in_at TEXT NOT NULL,
            checked_out_at TEXT,
            FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE RESTRICT,
            FOREIGN KEY (attendee_id) REFERENCES attendees(id) ON DELETE RESTRICT,
            UNIQUE (session_id, attendee_id)
        );",
    )?;

    tx.execute_batch(
        // Indexes for common query patterns
        "CREATE INDEX IF NOT EXISTS idx_attendance_session_id ON attendance_records(session_id);",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_attendance_attendee_id ON attendance_records(attendee_id);",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_eligibility_session_id ON session_eligibility(session_id);",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_eligibility_attendee_id ON session_eligibility(attendee_id);",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sessions_status ON sessions(status);",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_attendees_status ON attendees(status);",
    )?;

    tx.commit()?;
    Ok(())
}

/// Migration 002: Add attendee_code column to attendees table.
/// Existing records get their id value as attendee_code for backward compatibility.
pub(crate) fn apply_migration_002(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;

    // Add attendee_code column
    tx.execute_batch(
        "ALTER TABLE attendees ADD COLUMN attendee_code TEXT;",
    )?;

    // Populate existing records: set attendee_code = id for backward compatibility
    tx.execute_batch(
        "UPDATE attendees SET attendee_code = id WHERE attendee_code IS NULL;",
    )?;

    tx.commit()?;
    Ok(())
}

/// Migration 003: Add UNIQUE constraint on attendee_code.
/// Checks existing records for conflicts before applying the constraint.
/// If conflicts exist, the migration fails to avoid data loss.
pub(crate) fn apply_migration_003(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;

    // Check for duplicate attendee_code values (excluding NULLs)
    let duplicate_count: i64 = tx.query_row(
        "SELECT COUNT(*) FROM (
            SELECT attendee_code, COUNT(*) as cnt
            FROM attendees
            WHERE attendee_code IS NOT NULL AND attendee_code != ''
            GROUP BY attendee_code
            HAVING cnt > 1
        )",
        [],
        |row| row.get(0)
    )?;

    if duplicate_count > 0 {
        return Err(rusqlite::Error::InvalidQuery);
    }

    // Add UNIQUE constraint on attendee_code
    tx.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_attendees_attendee_code ON attendees(attendee_code);",
    )?;

    tx.commit()?;
    Ok(())
}

/// Migration 004: Create session_qr_challenges table for QR attendance engine.
/// Stores issued QR challenge metadata with expiry and active state.
pub(crate) fn apply_migration_004(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;

    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS session_qr_challenges (
            id TEXT PRIMARY KEY NOT NULL,
            session_id TEXT NOT NULL,
            challenge_id TEXT NOT NULL UNIQUE,
            payload TEXT NOT NULL,
            signature TEXT NOT NULL,
            issued_at TEXT NOT NULL,
            expires_at TEXT NOT NULL,
            is_active INTEGER NOT NULL DEFAULT 1,
            FOREIGN KEY (session_id) REFERENCES sessions(id) ON DELETE CASCADE
        );",
    )?;

    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_qr_challenges_session_id
         ON session_qr_challenges(session_id);",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_qr_challenges_expires_at
         ON session_qr_challenges(expires_at);",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_qr_challenges_active
         ON session_qr_challenges(session_id, is_active) WHERE is_active = 1;",
    )?;

    tx.commit()?;
    Ok(())
}

/// Migration 005: Workstation identity and device enrollment tables.
///
/// Creates tables for:
///   - workstation_identities: Persisted workstation identity metadata
///   - attendee_devices: Registered attendee mobile devices
///   - enrollment_tokens: One-time enrollment tokens
///
/// Private keys are NOT stored in SQLite - they are protected via DPAPI
/// in the workstation_identity module's file-based storage.
pub(crate) fn apply_migration_005(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;

    // Workstation identity metadata (public keys only - private keys in DPAPI)
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS workstation_identities (
            workstation_id TEXT PRIMARY KEY NOT NULL,
            ed25519_public_key TEXT NOT NULL,
            x25519_public_key TEXT NOT NULL,
            created_at TEXT NOT NULL,
            identity_version INTEGER NOT NULL DEFAULT 1
        );",
    )?;

    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_workstation_identities_id
         ON workstation_identities(workstation_id);",
    )?;

    // Attendee device registrations
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS attendee_devices (
            device_id TEXT PRIMARY KEY NOT NULL,
            attendee_id TEXT NOT NULL,
            workstation_id TEXT NOT NULL,
            device_public_key TEXT NOT NULL,
            device_name TEXT,
            registered_at TEXT NOT NULL,
            last_seen_at TEXT,
            is_active INTEGER NOT NULL DEFAULT 1,
            revoked_at TEXT,
            revocation_reason TEXT,
            FOREIGN KEY (attendee_id) REFERENCES attendees(id) ON DELETE CASCADE,
            FOREIGN KEY (workstation_id) REFERENCES workstation_identities(workstation_id)
        );",
    )?;

    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_attendee_devices_attendee
         ON attendee_devices(attendee_id);",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_attendee_devices_workstation
         ON attendee_devices(workstation_id);",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_attendee_devices_active
         ON attendee_devices(attendee_id, workstation_id, is_active) WHERE is_active = 1;",
    )?;

    // One-time enrollment tokens (stored as SHA-256 hashes, not plaintext)
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS enrollment_tokens (
            token_hash TEXT PRIMARY KEY NOT NULL,
            attendee_id TEXT NOT NULL,
            workstation_id TEXT NOT NULL,
            expires_at INTEGER NOT NULL,
            consumed INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL,
            FOREIGN KEY (attendee_id) REFERENCES attendees(id) ON DELETE CASCADE,
            FOREIGN KEY (workstation_id) REFERENCES workstation_identities(workstation_id)
        );",
    )?;

    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_enrollment_tokens_token
         ON enrollment_tokens(token_hash);",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_enrollment_tokens_attendee
         ON enrollment_tokens(attendee_id);",
    )?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_enrollment_tokens_expires
         ON enrollment_tokens(expires_at);",
    )?;

    tx.commit()?;
    Ok(())
}

/// Migration 006: Add request_id column to attendance_records for replay protection.
/// This column stores the client-generated request ID so that replayed attendance
/// submissions can be detected and rejected.
pub(crate) fn apply_migration_006(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;

    // Add request_id column (nullable for backward compatibility with existing records)
    tx.execute_batch(
        "ALTER TABLE attendance_records ADD COLUMN request_id TEXT;",
    )?;

    // Add UNIQUE constraint on request_id to prevent duplicate request processing
    tx.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS idx_attendance_records_request_id
         ON attendance_records(request_id) WHERE request_id IS NOT NULL;",
    )?;

    tx.commit()?;
    Ok(())
}

pub(crate) fn apply_migration_007(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(
        "CREATE TABLE session_locations (
            session_id TEXT PRIMARY KEY NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
            latitude REAL NOT NULL CHECK (latitude BETWEEN -90 AND 90),
            longitude REAL NOT NULL CHECK (longitude BETWEEN -180 AND 180),
            radius_meters REAL NOT NULL CHECK (radius_meters > 0)
        );",
    )?;
    tx.execute(
        "INSERT INTO schema_version (version, applied_at) VALUES (7, ?1)",
        [chrono::Utc::now().to_rfc3339()],
    )?;
    tx.commit()
}

pub(crate) fn apply_migration_009(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(
        "ALTER TABLE attendance_records ADD COLUMN source TEXT NOT NULL DEFAULT 'legacy'
         CHECK (source IN ('legacy', 'manual', 'verified'));
         UPDATE attendance_records SET source = 'verified' WHERE request_id IS NOT NULL;",
    )?;
    tx.execute(
        "INSERT INTO schema_version (version, applied_at) VALUES (9, ?1)",
        [chrono::Utc::now().to_rfc3339()],
    )?;
    tx.commit()
}

pub(crate) fn apply_migration_010(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(
        "ALTER TABLE sections ADD COLUMN registration_fields TEXT;
         ALTER TABLE sessions ADD COLUMN expected_attendees INTEGER
           CHECK(expected_attendees IS NULL OR (typeof(expected_attendees) = 'integer' AND expected_attendees >= 0));",
    )?;
    tx.execute(
        "INSERT INTO schema_version (version, applied_at) VALUES (10, ?1)",
        [chrono::Utc::now().to_rfc3339()],
    )?;
    tx.commit()
}

pub(crate) fn apply_migration_011(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(
        "ALTER TABLE sessions ADD COLUMN eligibility_customized INTEGER NOT NULL DEFAULT 0
         CHECK (eligibility_customized IN (0, 1));",
    )?;
    tx.execute(
        "INSERT INTO schema_version (version, applied_at) VALUES (11, ?1)",
        [chrono::Utc::now().to_rfc3339()],
    )?;
    tx.commit()
}
