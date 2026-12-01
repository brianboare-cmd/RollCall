//! RollCall — offline-first attendance management.
//! Domain commands (classes, attendance sessions, verification) are registered
//! here as the engine is implemented.
//! The database layer is initialized here; frontend commands will be added as
//! features are built.

mod database;

use crate::database::attendance_verification::{
    record_attendance_verified, verify_attendance_message, AttendanceRecordResult,
    VerificationContext,
};
use crate::database::connection::db_exists;
use crate::database::connection::db_path;
use crate::database::connection::open_db;
use crate::database::enrollment::{
    consume_enrollment_token, generate_enrollment_token, list_attendee_devices,
    register_device, replace_device, revoke_device, DeviceRegistrationRequest,
    EnrollmentTokenResponse,
};
use crate::database::qr_challenge::{
    QrChallengeExpiryResponse, QrChallengeInvalidationResponse, QrChallengeResponse,
};
use crate::database::repository::{
    AttendeeRepository, CsvImportPreview, ImportSummary,
};
use crate::database::session_repository::SessionRepository;
use crate::database::schema::init_schema;
use crate::database::workstation_identity::{
    load_or_create_identity, persist_identity_metadata, WorkstationIdentityPublic,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json;
use tauri::{AppHandle, Emitter};

/// Command: returns database status information as a structured object.
#[tauri::command]
fn database_status(app_handle: AppHandle) -> Result<DatabaseStatusResponse, String> {
    let initialized = db_exists(&app_handle);
    let version = if initialized {
        let conn = open_db(&app_handle).map_err(|e| e.to_string())?;
        let version: i32 = conn
            .query_row("SELECT COALESCE(MAX(version), 0) FROM schema_version", [], |row| {
                row.get(0)
            })
            .unwrap_or(0);
        version
    } else {
        0
    };
    let path = db_path(&app_handle)
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .to_string();
    Ok(DatabaseStatusResponse {
        initialized,
        version,
        path,
    })
}

/// Structured response for database status.
#[derive(Debug, Clone, serde::Serialize)]
pub struct DatabaseStatusResponse {
    pub initialized: bool,
    pub version: i32,
    pub path: String,
}

/// Command: list all attendees.
#[tauri::command]
fn list_attendees(app_handle: AppHandle) -> Result<Vec<crate::database::models::Attendee>, String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.list_attendees().map_err(|e| e.to_string())
}

/// Command: get a single attendee by ID.
#[tauri::command]
fn get_attendee(
    app_handle: AppHandle,
    id: String,
) -> Result<Option<crate::database::models::Attendee>, String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.get_attendee(&id).map_err(|e| e.to_string())
}

/// Command: create a new attendee.
#[tauri::command]
fn create_attendee(
    app_handle: AppHandle,
    attendee: crate::database::models::Attendee,
) -> Result<crate::database::models::Attendee, String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.create_attendee(&attendee).map_err(|e| e.to_string())
}

/// Command: update an existing attendee.
#[tauri::command]
fn update_attendee(
    app_handle: AppHandle,
    attendee: crate::database::models::Attendee,
) -> Result<crate::database::models::Attendee, String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.update_attendee(&attendee).map_err(|e| e.to_string())
}

/// Command: delete an attendee.
#[tauri::command]
fn delete_attendee(app_handle: AppHandle, id: String) -> Result<(), String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.delete_attendee(&id).map_err(|e| e.to_string())
}

/// Command: list all sessions.
#[tauri::command]
fn list_sessions(app_handle: AppHandle) -> Result<Vec<crate::database::models::Session>, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.list_sessions().map_err(|e| e.to_string())
}

/// Command: get a single session by ID.
#[tauri::command]
fn get_session(
    app_handle: AppHandle,
    id: String,
) -> Result<Option<crate::database::models::Session>, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.get_session(&id).map_err(|e| e.to_string())
}

/// Command: create a new session.
#[tauri::command]
fn create_session(
    app_handle: AppHandle,
    session: crate::database::models::Session,
) -> Result<crate::database::models::Session, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.create_session(&session).map_err(|e| e.to_string())
}

/// Command: update an existing session.
#[tauri::command]
fn update_session(
    app_handle: AppHandle,
    session: crate::database::models::Session,
) -> Result<crate::database::models::Session, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.update_session(&session).map_err(|e| e.to_string())
}

/// Command: change session status.
#[tauri::command]
fn change_session_status(
    app_handle: AppHandle,
    id: String,
    new_status: String,
) -> Result<crate::database::models::Session, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.change_session_status(&id, &new_status).map_err(|e| e.to_string())
}

/// Command: delete a session.
#[tauri::command]
fn delete_session(app_handle: AppHandle, id: String) -> Result<(), String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.delete_session(&id).map_err(|e| e.to_string())
}

/// Command: get eligible attendees for a session.
#[tauri::command]
fn get_session_attendees(
    app_handle: AppHandle,
    session_id: String,
) -> Result<Vec<crate::database::models::Attendee>, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.get_session_attendees(&session_id).map_err(|e| e.to_string())
}

/// Command: set eligibility roster for a session.
#[tauri::command]
fn set_session_attendees(
    app_handle: AppHandle,
    session_id: String,
    attendee_ids: Vec<String>,
) -> Result<(), String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.set_session_attendees(&session_id, &attendee_ids)
        .map_err(|e| e.to_string())
}

/// Command: preview a CSV import without modifying the database.
#[tauri::command]
fn preview_csv_import(app_handle: AppHandle, file_path: String) -> Result<CsvImportPreview, String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.preview_csv_import(&file_path)
}

/// Command: confirm and execute a CSV import within a SQLite transaction.
#[tauri::command]
fn confirm_csv_import(
    app_handle: AppHandle,
    file_path: String,
    duplicate_handling: String,
    update_ids: Vec<String>,
) -> Result<ImportSummary, String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.confirm_csv_import(&file_path, &duplicate_handling, &update_ids)
}

/// Command: export attendees to CSV format.
#[tauri::command]
fn export_attendees_csv(app_handle: AppHandle, attendee_ids: Option<Vec<String>>) -> Result<String, String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|e| e.to_string())?;
    let ids = attendee_ids.as_deref();
    repo.export_attendees_csv(ids)
}

/// Command: download a blank CSV template with supported column headers.
#[tauri::command]
fn download_csv_template() -> Result<String, String> {
    Ok("Full Name,Attendee ID,Email,Phone,Organisation,Department,Status\n".to_string())
}

// ============================================================================
// QR Challenge Commands
// ============================================================================

/// Command: get the currently active (In Progress) session.
#[tauri::command]
fn get_active_session(
    app_handle: AppHandle,
) -> Result<Option<crate::database::models::Session>, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.get_active_session().map_err(|e| e.to_string())
}

/// Command: get or create the current valid QR challenge for a session.
#[tauri::command]
fn get_qr_challenge(
    app_handle: AppHandle,
    session_id: String,
) -> Result<QrChallengeResponse, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.get_qr_challenge(&app_handle, &session_id)
}

/// Command: get challenge expiry information for a session.
#[tauri::command]
fn get_qr_challenge_expiry(
    app_handle: AppHandle,
    session_id: String,
) -> Result<QrChallengeExpiryResponse, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.get_qr_challenge_expiry(&app_handle, &session_id)
}

/// Command: invalidate all active QR challenges for a session.
#[tauri::command]
fn invalidate_qr_challenge(
    app_handle: AppHandle,
    session_id: String,
) -> Result<QrChallengeInvalidationResponse, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.invalidate_qr_challenges(&session_id)
}

// ============================================================================
// Workstation Identity Commands
// ============================================================================

/// Command: get the public workstation identity.
#[tauri::command]
fn get_workstation_identity(
    app_handle: AppHandle,
) -> Result<WorkstationIdentityPublic, String> {
    load_or_create_identity(&app_handle)
}

/// Command: initialize workstation identity and persist metadata to database.
#[tauri::command]
fn initialize_workstation_identity(
    app_handle: AppHandle,
) -> Result<WorkstationIdentityPublic, String> {
    let identity = load_or_create_identity(&app_handle)?;
    let conn = open_db(&app_handle).map_err(|e| e.to_string())?;
    persist_identity_metadata(&conn, &identity).map_err(|e| e.to_string())?;
    Ok(identity)
}

// ============================================================================
// Enrollment Commands
// ============================================================================

/// Command: generate a one-time enrollment token for an attendee.
#[tauri::command]
fn generate_enrollment_token_cmd(
    app_handle: AppHandle,
    attendee_id: String,
) -> Result<EnrollmentTokenResponse, String> {
    let conn = open_db(&app_handle).map_err(|e| e.to_string())?;
    let identity = load_full_identity_for_cmd(&app_handle)?;
    generate_enrollment_token(&conn, &identity, attendee_id)
}

/// Command: register an attendee device with proof-of-possession.
#[tauri::command]
fn register_device_cmd(
    app_handle: AppHandle,
    request: DeviceRegistrationRequest,
) -> Result<crate::database::enrollment::DeviceRegistrationResponse, String> {
    let conn = open_db(&app_handle).map_err(|e| e.to_string())?;
    let identity = load_full_identity_for_cmd(&app_handle)?;
    register_device(&conn, &identity, request)
}

/// Command: list registered devices for an attendee.
#[tauri::command]
fn list_attendee_devices_cmd(
    app_handle: AppHandle,
    attendee_id: String,
) -> Result<Vec<crate::database::enrollment::AttendeeDevice>, String> {
    let conn = open_db(&app_handle).map_err(|e| e.to_string())?;
    let identity = load_or_create_identity(&app_handle)?;
    list_attendee_devices(&conn, &attendee_id, &identity.workstation_id)
}

/// Command: revoke an attendee device.
#[tauri::command]
fn revoke_device_cmd(
    app_handle: AppHandle,
    device_id: String,
    reason: Option<String>,
) -> Result<(), String> {
    let conn = open_db(&app_handle).map_err(|e| e.to_string())?;
    revoke_device(&conn, &device_id, reason)
}

/// Command: replace an attendee device.
#[tauri::command]
fn replace_device_cmd(
    app_handle: AppHandle,
    old_device_id: String,
    request: DeviceRegistrationRequest,
) -> Result<crate::database::enrollment::DeviceRegistrationResponse, String> {
    let mut conn = open_db(&app_handle).map_err(|e| e.to_string())?;
    let identity = load_full_identity_for_cmd(&app_handle)?;
    replace_device(&mut conn, &identity, &old_device_id, request)
}

// ============================================================================
// Attendance Verification Command
// ============================================================================

/// Command: verify an attendance check-in message.
#[tauri::command]
fn verify_attendance_message_cmd(
    app_handle: AppHandle,
    context: VerificationContextCmd,
) -> Result<crate::database::attendance_verification::AttendanceVerificationResult, String> {
    let conn = open_db(&app_handle).map_err(|e| e.to_string())?;
    let identity = load_full_identity_for_cmd(&app_handle)?;
    let hmac_secret = load_qr_hmac_secret(&app_handle)?;

    let vcontext = crate::database::attendance_verification::VerificationContext {
        workstation_id: &identity.workstation_id,
        session_id: &context.session_id,
        challenge_id: &context.challenge_id,
        challenge_payload: &context.challenge_payload,
        challenge_signature: &context.challenge_signature,
        attendee_message: &context.attendee_message,
        attendee_signature: &context.attendee_signature,
        attendee_device_public_key: &context.attendee_device_public_key,
        hmac_secret: &hmac_secret,
    };

    verify_attendance_message(&conn, vcontext)
}

/// Command: record a verified attendance check-in atomically.
/// Runs all verification checks inside a single database transaction and
/// inserts the attendance record only if every check passes.
#[tauri::command]
fn record_attendance_cmd(
    app_handle: AppHandle,
    context: VerificationContextCmd,
    request_id: String,
) -> Result<AttendanceRecordResult, String> {
    let mut conn = open_db(&app_handle).map_err(|e| e.to_string())?;
    let identity = load_full_identity_for_cmd(&app_handle)?;
    let hmac_secret = load_qr_hmac_secret(&app_handle)?;

    let vcontext = VerificationContext {
        workstation_id: &identity.workstation_id,
        session_id: &context.session_id,
        challenge_id: &context.challenge_id,
        challenge_payload: &context.challenge_payload,
        challenge_signature: &context.challenge_signature,
        attendee_message: &context.attendee_message,
        attendee_signature: &context.attendee_signature,
        attendee_device_public_key: &context.attendee_device_public_key,
        hmac_secret: &hmac_secret,
    };

    let result = record_attendance_verified(&mut conn, &vcontext, &request_id)?;

    // Emit a Tauri event only after a successful database commit,
    // so frontend listeners can refresh attendance displays.
    if let AttendanceRecordResult::Recorded { attendee_id, .. } = &result {
        let _ = app_handle.emit("attendance-recorded", serde_json::json!({
            "session_id": context.session_id,
            "attendee_id": attendee_id,
            "timestamp": Utc::now().to_rfc3339(),
        }));
    }

    Ok(result)
}

// ============================================================================
// Attendance Retrieval Commands (Step 14)
// ============================================================================

/// Command: get attendance records for a session.
#[tauri::command]
fn get_session_attendance_records(
    app_handle: AppHandle,
    session_id: String,
) -> Result<Vec<crate::database::models::AttendanceRecord>, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.get_attendance_records_by_session(&session_id)
        .map_err(|e| e.to_string())
}

/// Command: get attendance records for an attendee.
#[tauri::command]
fn get_attendee_attendance_records(
    app_handle: AppHandle,
    attendee_id: String,
) -> Result<Vec<crate::database::models::AttendanceRecord>, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.get_attendance_records_by_attendee(&attendee_id)
        .map_err(|e| e.to_string())
}

/// Command: get attendance statistics for a session.
/// Returns (expected, present, absent, rate).
#[tauri::command]
fn get_session_attendance_stats(
    app_handle: AppHandle,
    session_id: String,
) -> Result<(i64, i64, i64, f64), String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.get_session_attendance_stats(&session_id)
        .map_err(|e| e.to_string())
}

/// Command: get recent check-ins for a session.
#[tauri::command]
fn get_session_recent_checkins(
    app_handle: AppHandle,
    session_id: String,
    limit: i64,
) -> Result<Vec<crate::database::models::AttendanceRecord>, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.get_recent_checkins(&session_id, limit)
        .map_err(|e| e.to_string())
}

/// Command: get eligible attendees who have not checked in for a session.
#[tauri::command]
fn get_session_not_checked_in(
    app_handle: AppHandle,
    session_id: String,
) -> Result<Vec<crate::database::models::Attendee>, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.get_eligible_not_checked_in(&session_id)
        .map_err(|e| e.to_string())
}

// ============================================================================
// Helper Functions
// ============================================================================

/// Load the full workstation identity (with private keys) for signing operations.
fn load_full_identity_for_cmd(app_handle: &AppHandle) -> Result<crate::database::workstation_identity::WorkstationIdentity, String> {
    crate::database::workstation_identity::load_full_identity(app_handle)
}

/// Load the QR HMAC secret key.
fn load_qr_hmac_secret(app_handle: &AppHandle) -> Result<Vec<u8>, String> {
    crate::database::qr_challenge::load_or_create_secret_key(app_handle)
}

/// Command context for attendance verification (serializable).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationContextCmd {
    pub session_id: String,
    pub challenge_id: String,
    pub challenge_payload: String,
    pub challenge_signature: String,
    pub attendee_message: String,
    pub attendee_signature: String,
    pub attendee_device_public_key: String,
    pub request_id: String,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Initialize the database schema on first launch.
            if let Err(e) = init_schema(app.handle()) {
                eprintln!("Failed to initialize database schema: {}", e);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            database_status,
            list_attendees,
            get_attendee,
            create_attendee,
            update_attendee,
            delete_attendee,
            list_sessions,
            get_session,
            create_session,
            update_session,
            change_session_status,
            delete_session,
            get_session_attendees,
            set_session_attendees,
            preview_csv_import,
            confirm_csv_import,
            export_attendees_csv,
            download_csv_template,
            get_active_session,
            get_qr_challenge,
            get_qr_challenge_expiry,
            invalidate_qr_challenge,
            get_workstation_identity,
            initialize_workstation_identity,
            generate_enrollment_token_cmd,
            register_device_cmd,
            list_attendee_devices_cmd,
            revoke_device_cmd,
            replace_device_cmd,
            verify_attendance_message_cmd,
            record_attendance_cmd,
            get_session_attendance_records,
            get_attendee_attendance_records,
            get_session_attendance_stats,
            get_session_recent_checkins,
            get_session_not_checked_in
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
