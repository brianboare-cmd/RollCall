use crate::database::models::Attendee;
use crate::database::models::AttendanceRecord;
use crate::database::models::Session;
use crate::database::models::SessionEligibility;
use rusqlite::Connection;
use rusqlite::Result;
use std::path::PathBuf;
use tauri::AppHandle;
use tauri::Manager;

/// Opens (creating if necessary) the RollCall SQLite database at the
/// platform-appropriate application data directory.
///
/// The database file is named `rollcall.db`. Foreign key enforcement is
/// enabled on every connection.
pub fn open_db(app_handle: &AppHandle) -> Result<Connection> {
    let dir = app_handle
        .path()
        .app_local_data_dir()
        .or_else(|_| Err(rusqlite::Error::InvalidQuery))?;
    std::fs::create_dir_all(&dir).map_err(|_e| rusqlite::Error::InvalidQuery)?;
    let db_path = dir.join("rollcall.db");
    let conn = Connection::open(&db_path).map_err(|_e| rusqlite::Error::InvalidQuery)?;
    conn.pragma_update(None, "foreign_keys", "ON").map_err(|_e| rusqlite::Error::InvalidQuery)?;
    Ok(conn)
}

/// Returns the path to the RollCall database file without opening it.
pub fn db_path(app_handle: &AppHandle) -> Result<PathBuf> {
    let dir = app_handle
        .path()
        .app_local_data_dir()
        .or_else(|_| Err(rusqlite::Error::InvalidQuery))?;
    Ok(dir.join("rollcall.db"))
}

/// Check whether the database file already exists on disk.
pub fn db_exists(app_handle: &AppHandle) -> bool {
    match db_path(app_handle) {
        Ok(p) => p.exists(),
        Err(_) => false,
    }
}

// Helper trait to convert a Rusqlite row into our domain models.
pub trait FromRow<T> {
    fn from_row(row: &rusqlite::Row<'_>) -> Result<T>;
}

impl FromRow<Attendee> for rusqlite::Row<'_> {
    fn from_row(row: &rusqlite::Row<'_>) -> Result<Attendee> {
        Ok(Attendee {
            id: row.get(0)?,
            attendee_code: row.get(1)?,
            full_name: row.get(2)?,
            email: row.get(3)?,
            phone: row.get(4)?,
            organisation: row.get(5)?,
            department: row.get(6)?,
            status: row.get(7)?,
            registration_date: row.get(8)?,
            created_at: row.get(9)?,
            updated_at: row.get(10)?,
        })
    }
}

impl FromRow<Session> for rusqlite::Row<'_> {
    fn from_row(row: &rusqlite::Row<'_>) -> Result<Session> {
        Ok(Session {
            id: row.get(0)?,
            name: row.get(1)?,
            description: row.get(2)?,
            date: row.get(3)?,
            start_time: row.get(4)?,
            end_time: row.get(5)?,
            location: row.get(6)?,
            expected_attendees: row.get(10)?,
            status: row.get(7)?,
            created_at: row.get(8)?,
            updated_at: row.get(9)?,
        })
    }
}

impl FromRow<SessionEligibility> for rusqlite::Row<'_> {
    fn from_row(row: &rusqlite::Row<'_>) -> Result<SessionEligibility> {
        Ok(SessionEligibility {
            session_id: row.get(0)?,
            attendee_id: row.get(1)?,
        })
    }
}

impl FromRow<AttendanceRecord> for rusqlite::Row<'_> {
    fn from_row(row: &rusqlite::Row<'_>) -> Result<AttendanceRecord> {
        Ok(AttendanceRecord {
            id: row.get(0)?,
            session_id: row.get(1)?,
            attendee_id: row.get(2)?,
            checked_in_at: row.get(3)?,
            checked_out_at: row.get(4)?,
            source: row.get(5)?,
            attendee_name: row.get(6)?,
        })
    }
}
