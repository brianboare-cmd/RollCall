use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Database model for an attendee record.
/// Mirrors the frontend Attendee type in src/features/attendees/mockData.ts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Attendee {
    pub id: String,
    pub attendee_code: String,
    pub full_name: String,
    pub email: String,
    pub phone: Option<String>,
    pub organisation: Option<String>,
    pub department: Option<String>,
    pub status: String,
    pub registration_date: String,
    pub created_at: String,
    pub updated_at: Option<String>,
}

/// Database model for an attendance session.
/// Mirrors the frontend Session type in src/features/sessions/mockData.ts.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub date: String,
    pub start_time: String,
    pub end_time: Option<String>,
    pub location: Option<String>,
    pub expected_attendees: Option<i64>,
    pub status: String,
    pub created_at: String,
    pub updated_at: Option<String>,
}

/// Join table linking sessions to eligible attendees.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionEligibility {
    pub session_id: String,
    pub attendee_id: String,
}

/// Database model for an attendance record (check-in).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceRecord {
    pub id: String,
    pub session_id: String,
    pub attendee_id: String,
    pub checked_in_at: String,
    pub checked_out_at: Option<String>,
    pub source: String,
    pub attendee_name: String,
}

/// Helper to generate a new ULID-style string identifier.
pub fn new_id() -> String {
    Uuid::new_v4().to_string()
}
