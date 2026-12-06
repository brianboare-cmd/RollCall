//! RollCall — offline-first attendance management.
//! Domain commands (classes, attendance sessions, verification) are registered
//! here as the engine is implemented.
//! The database layer is initialized here; frontend commands will be added as
//! features are built.

mod database;
#[cfg(target_os = "windows")]
mod window_chrome;

use crate::database::attendance_verification::{
    record_attendance_verified, verify_attendance_message, AttendanceProof, AttendanceRecordResult,
};
use crate::database::phone_checkin::process_phone_checkin;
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
use crate::database::session_repository::{SessionRepository, SessionSetup};
use crate::database::session_location::SessionLocation;
use crate::database::transport_models::{AttendanceOutcome, AttendanceSubmissionRequest, AttendanceSubmissionResponse};
use crate::database::schema::init_schema;
use crate::database::workstation_identity::{
    load_or_create_identity, persist_identity_metadata, WorkstationIdentityPublic,
};
use chrono::Utc;
use serde::Serialize;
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
    repo.delete_attendee(&id).map_err(|err| match err {
        rusqlite::Error::InvalidQuery => "This attendee is part of a saved session. Set them to Inactive to keep the attendance history.".into(),
        other => other.to_string(),
    })
}

/// Command: list all sessions.
#[tauri::command]
fn list_sessions(app_handle: AppHandle, section_id: Option<String>) -> Result<Vec<crate::database::models::Session>, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.list_sessions_in_section(section_id.as_deref()).map_err(|e| e.to_string())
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
    section_id: Option<String>,
    setup: Option<SessionSetup>,
) -> Result<crate::database::models::Session, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    if let Some(setup) = setup {
        return repo.save_with_setup(&session, section_id.as_deref(), false, &setup);
    }
    repo.create_session_in_section(&session, section_id.as_deref()).map_err(|e| e.to_string())
}

/// Command: update an existing session.
#[tauri::command]
fn update_session(
    app_handle: AppHandle,
    session: crate::database::models::Session,
    setup: Option<SessionSetup>,
) -> Result<crate::database::models::Session, String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|e| e.to_string())?;
    if let Some(setup) = setup {
        return repo.save_with_setup(&session, None, true, &setup);
    }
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
fn preview_csv_import(app_handle: AppHandle, file_path: String, section_id: Option<String>) -> Result<CsvImportPreview, String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.preview_csv_import_in_section(&file_path, section_id.as_deref())
}

/// Command: confirm and execute a CSV import within a SQLite transaction.
#[tauri::command]
fn confirm_csv_import(
    app_handle: AppHandle,
    file_path: String,
    duplicate_handling: String,
    update_ids: Vec<String>,
    section_id: Option<String>,
) -> Result<ImportSummary, String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|e| e.to_string())?;
    repo.confirm_csv_import_in_section(&file_path, &duplicate_handling, &update_ids, section_id.as_deref())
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
    context: AttendanceProof,
) -> Result<crate::database::attendance_verification::AttendanceVerificationResult, String> {
    let conn = open_db(&app_handle).map_err(|e| e.to_string())?;
    let identity = load_full_identity_for_cmd(&app_handle)?;
    let hmac_secret = load_qr_hmac_secret(&app_handle)?;

    verify_attendance_message(&conn, context.context(&identity.workstation_id, &hmac_secret))
}

/// Command: record a verified attendance check-in atomically.
/// Runs all verification checks inside a single database transaction and
/// inserts the attendance record only if every check passes.
#[tauri::command]
fn record_attendance_cmd(
    app_handle: AppHandle,
    context: AttendanceProof,
) -> Result<AttendanceRecordResult, String> {
    let mut conn = open_db(&app_handle).map_err(|e| e.to_string())?;
    let identity = load_full_identity_for_cmd(&app_handle)?;
    let hmac_secret = load_qr_hmac_secret(&app_handle)?;

    let vcontext = context.context(&identity.workstation_id, &hmac_secret);
    let result = record_attendance_verified(&mut conn, &vcontext)?;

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

/// Workstation-local entry point for a decoded, signed phone submission.
#[tauri::command]
fn process_phone_checkin_cmd(app_handle: AppHandle, request: AttendanceSubmissionRequest) -> AttendanceSubmissionResponse {
    let response = (|| {
        let mut conn = open_db(&app_handle).map_err(|err| err.to_string())?;
        let identity = load_full_identity_for_cmd(&app_handle)?;
        let hmac_secret = load_qr_hmac_secret(&app_handle)?;
        Ok::<_, String>(process_phone_checkin(&mut conn, &identity.workstation_id, &hmac_secret, &request))
    })().unwrap_or_else(|_| AttendanceSubmissionResponse {
        request_id: request.proof.request_id,
        session_id: request.proof.session_id,
        outcome: AttendanceOutcome::Unavailable,
    });

    if let AttendanceOutcome::Recorded { recorded_at } = &response.outcome {
        let _ = app_handle.emit("attendance-recorded", serde_json::json!({
            "session_id": response.session_id,
            "timestamp": recorded_at,
        }));
    }
    response
}

// ============================================================================
// Attendance Retrieval Commands (Step 14)
// ============================================================================

/// Command: record an explicit check-in from the desktop operator window.
#[tauri::command]
fn record_manual_checkin(
    app_handle: AppHandle,
    window: tauri::WebviewWindow,
    session_id: String,
    attendee_id: String,
) -> Result<bool, String> {
    if window.label() != "main" {
        return Err("Manual check-in is only available in the desktop operator window.".into());
    }
    let mut repo = SessionRepository::new(&app_handle).map_err(|err| err.to_string())?;
    let added = repo.record_manual_checkin(&session_id, &attendee_id)?;
    if added {
        let _ = app_handle.emit("attendance-recorded", serde_json::json!({
            "session_id": session_id,
            "attendee_id": attendee_id,
        }));
    }
    Ok(added)
}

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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            #[cfg(target_os = "windows")]
            window_chrome::install(app.handle());

            // Initialize the database schema on first launch.
            if let Err(e) = init_schema(app.handle()) {
                eprintln!("Failed to initialize database schema: {}", e);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            database_status,
            list_attendees,
            list_sections,
            count_section_attendees,
            save_section,
            delete_section,
            list_section_attendees,
            register_section_attendee,
            add_existing_section_attendee,
            remove_section_attendee,
            get_attendee,
            create_attendee,
            update_attendee,
            delete_attendee,
            list_sessions,
            get_session,
            create_session,
            update_session,
            change_session_status,
            start_section_session,
            delete_session,
            get_session_attendees,
            get_session_eligibility_selection,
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
            process_phone_checkin_cmd,
            get_session_location,
            save_session_location,
            get_desktop_location,
            get_session_attendance_records,
            get_attendee_attendance_records,
            get_session_attendance_stats,
            get_session_recent_checkins,
            record_manual_checkin,
            get_session_not_checked_in
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[tauri::command]
fn get_session_location(
    app_handle: AppHandle,
    session_id: String,
) -> Result<Option<SessionLocation>, String> {
    let conn = open_db(&app_handle).map_err(|err| err.to_string())?;
    SessionLocation::load(&conn, &session_id).map_err(|err| err.to_string())
}

#[tauri::command]
fn save_session_location(
    app_handle: AppHandle,
    session_id: String,
    location: Option<SessionLocation>,
) -> Result<(), String> {
    let mut conn = open_db(&app_handle).map_err(|err| err.to_string())?;
    let tx = conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(|err| err.to_string())?;
    SessionLocation::replace(&tx, &session_id, location.as_ref())?;
    tx.commit().map_err(|err| err.to_string())
}

#[derive(Serialize)]
struct DesktopLocation {
    latitude: f64,
    longitude: f64,
    accuracy_meters: f64,
}

#[cfg(target_os = "windows")]
#[tauri::command]
async fn get_desktop_location(app_handle: AppHandle) -> Result<DesktopLocation, String> {
    use windows::Devices::Geolocation::{GeolocationAccessStatus, Geolocator, PositionAccuracy};
    use windows::Foundation::TimeSpan;

    // Windows requires this permission request on the foreground UI thread.
    let (sender, receiver) = std::sync::mpsc::sync_channel(1);
    app_handle
        .run_on_main_thread(move || {
            let _ = sender.send(Geolocator::RequestAccessAsync());
        })
        .map_err(|err| err.to_string())?;

    let request: windows_future::IAsyncOperation<GeolocationAccessStatus> =
        tauri::async_runtime::spawn_blocking(move || receiver.recv())
        .await
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?
        .map_err(|err| err.to_string())?;
    if request.await.map_err(|err| err.to_string())? != GeolocationAccessStatus::Allowed {
        return Err("Windows location access is unavailable. Enable location access in Windows Settings and try again.".into());
    }

    let locator = Geolocator::new().map_err(|err| err.to_string())?;
    locator
        .SetDesiredAccuracy(PositionAccuracy::High)
        .map_err(|err| err.to_string())?;
    let fix = locator
        .GetGeopositionAsyncWithAgeAndTimeout(
            TimeSpan { Duration: 0 },
            TimeSpan {
                Duration: 15 * 10_000_000,
            },
        )
        .map_err(|err| err.to_string())?
        .await
        .map_err(|err| err.to_string())?;
    let coordinates = fix.Coordinate().map_err(|err| err.to_string())?;
    let point = coordinates
        .Point()
        .and_then(|point| point.Position())
        .map_err(|err| err.to_string())?;
    let accuracy_meters = coordinates.Accuracy().map_err(|err| err.to_string())?;
    Ok(DesktopLocation {
        latitude: point.Latitude,
        longitude: point.Longitude,
        accuracy_meters,
    })
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
async fn get_desktop_location() -> Result<DesktopLocation, String> {
    Err("Automatic desktop location is available on Windows. Enter the venue coordinates.".into())
}

#[tauri::command]
fn list_sections(app_handle: AppHandle) -> Result<Vec<database::sections::Section>, String> {
    let conn = open_db(&app_handle).map_err(|err| err.to_string())?;
    database::sections::list(&conn).map_err(|err| err.to_string())
}

#[tauri::command]
fn count_section_attendees(app_handle: AppHandle) -> Result<i64, String> {
    let conn = open_db(&app_handle).map_err(|err| err.to_string())?;
    database::sections::count_unique_attendees(&conn).map_err(|err| err.to_string())
}

#[tauri::command]
fn save_section(app_handle: AppHandle, id: Option<String>, section: database::sections::SectionInput) -> Result<String, String> {
    let conn = open_db(&app_handle).map_err(|err| err.to_string())?;
    database::sections::save(&conn, id, section)
}

#[tauri::command]
fn delete_section(app_handle: AppHandle, section_id: String) -> Result<(), String> {
    let mut conn = open_db(&app_handle).map_err(|err| err.to_string())?;
    database::sections::delete(&mut conn, &section_id)
}

#[tauri::command]
fn list_section_attendees(app_handle: AppHandle, section_id: String) -> Result<Vec<database::sections::RosterEntry>, String> {
    let conn = open_db(&app_handle).map_err(|err| err.to_string())?;
    database::sections::roster(&conn, &section_id).map_err(|err| err.to_string())
}

#[tauri::command]
fn register_section_attendee(app_handle: AppHandle, section_id: String, mut attendee: database::models::Attendee) -> Result<database::models::Attendee, String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|err| err.to_string())?;
    if let Some(fields) = database::sections::registration_fields(&repo.conn, &section_id)
        .map_err(|err| err.to_string())?
    {
        database::sections::apply_registration_fields(&mut attendee, &fields)?;
    }
    repo.create_attendee_in_section(&attendee, Some(&section_id)).map_err(|err| {
        if matches!(err, rusqlite::Error::InvalidQuery) {
            "Enter a name and an attendee ID that is not already in use.".into()
        } else {
            err.to_string()
        }
    })
}

#[tauri::command]
fn add_existing_section_attendee(app_handle: AppHandle, section_id: String, attendee_id: String) -> Result<(), String> {
    let mut repo = AttendeeRepository::new(&app_handle).map_err(|err| err.to_string())?;
    let mut attendee = repo.get_attendee(&attendee_id).map_err(|err| err.to_string())?
        .ok_or_else(|| "This attendee no longer exists.".to_string())?;
    if let Some(fields) = database::sections::registration_fields(&repo.conn, &section_id)
        .map_err(|err| err.to_string())?
    {
        // Apply the section's validation to a local copy only.
        database::sections::apply_registration_fields(&mut attendee, &fields)?;
    }
    repo.conn.execute(
        "INSERT INTO section_attendees (section_id, attendee_id) VALUES (?1, ?2)
         ON CONFLICT(section_id, attendee_id) DO NOTHING",
        rusqlite::params![section_id, attendee_id],
    ).map_err(|err| err.to_string())?;
    Ok(())
}

#[tauri::command]
fn remove_section_attendee(app_handle: AppHandle, section_id: String, attendee_id: String) -> Result<(), String> {
    let conn = open_db(&app_handle).map_err(|err| err.to_string())?;
    conn.execute(
        "DELETE FROM section_attendees WHERE section_id = ?1 AND attendee_id = ?2",
        rusqlite::params![section_id, attendee_id],
    ).map_err(|err| err.to_string())?;
    Ok(())
}

#[tauri::command]
fn start_section_session(
    app_handle: AppHandle,
    session_id: String,
) -> Result<(), String> {
    let mut repo = SessionRepository::new(&app_handle).map_err(|err| err.to_string())?;
    repo.start_section_session(&session_id)
}

#[tauri::command]
fn get_session_eligibility_selection(app_handle: AppHandle, session_id: String) -> Result<Option<Vec<String>>, String> {
    let repo = SessionRepository::new(&app_handle).map_err(|err| err.to_string())?;
    repo.get_session_eligibility_selection(&session_id).map_err(|err| err.to_string())
}
