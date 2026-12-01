use crate::database::connection::open_db;
use crate::database::models::Attendee;
use crate::database::models::Session;
use crate::database::models::new_id;
use crate::database::qr_challenge::{
    get_challenge_expiry, get_or_create_active_challenge, invalidate_challenges_for_session,
    QrChallengeExpiryResponse, QrChallengeInvalidationResponse, QrChallengeResponse,
};
use rusqlite::Connection;
use rusqlite::Result;
use tauri::AppHandle;

/// Repository for attendance session database operations.
pub struct SessionRepository {
    pub(crate) conn: Connection,
}

impl SessionRepository {
    pub fn new(app_handle: &AppHandle) -> Result<Self> {
        let conn = open_db(app_handle)?;
        Ok(Self { conn })
    }

    /// Create a repository from an existing connection (for testing).
    pub fn from_connection(conn: Connection) -> Self {
        Self { conn }
    }

    /// List all sessions, ordered by date and start_time descending.
    pub fn list_sessions(&mut self) -> Result<Vec<Session>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, date, start_time, end_time, location,
             status, created_at, updated_at
             FROM sessions ORDER BY date DESC, start_time DESC",
        )?;

        let rows = stmt.query_map([], |row| {
            Ok(Session {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                date: row.get(3)?,
                start_time: row.get(4)?,
                end_time: row.get(5)?,
                location: row.get(6)?,
                status: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
            })
        })?;

        let mut sessions = Vec::new();
        for row in rows {
            sessions.push(row?);
        }
        Ok(sessions)
    }

    /// Get a single session by ID.
    pub fn get_session(&mut self, id: &str) -> Result<Option<Session>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, date, start_time, end_time, location,
             status, created_at, updated_at
             FROM sessions WHERE id = ?1",
        )?;

        let result = stmt.query_row([id], |row| {
            Ok(Session {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                date: row.get(3)?,
                start_time: row.get(4)?,
                end_time: row.get(5)?,
                location: row.get(6)?,
                status: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
            })
        });

        match result {
            Ok(session) => Ok(Some(session)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Check if a session with the given name already exists (excluding a given ID).
    fn session_name_exists(&mut self, name: &str, exclude_id: Option<&str>) -> Result<bool> {
        let (sql, params): (&str, Vec<String>) = match exclude_id {
            Some(id) => (
                "SELECT COUNT(*) FROM sessions WHERE name = ?1 AND id != ?2",
                vec![name.to_string(), id.to_string()],
            ),
            None => (
                "SELECT COUNT(*) FROM sessions WHERE name = ?1",
                vec![name.to_string()],
            ),
        };

        let mut stmt = self.conn.prepare(sql)?;
        let params: Vec<&dyn rusqlite::ToSql> = params.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        let count: i64 = stmt.query_row(params.as_slice(), |row| row.get(0))?;
        Ok(count > 0)
    }

    /// Create a new session.
    pub fn create_session(&mut self, session: &Session) -> Result<Session> {
        // Validate required fields
        if session.name.trim().is_empty() {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if session.date.trim().is_empty() {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if session.start_time.trim().is_empty() {
            return Err(rusqlite::Error::InvalidQuery);
        }

        // Check for duplicate session name
        if self.session_name_exists(&session.name, None)? {
            return Err(rusqlite::Error::InvalidQuery);
        }

        let id = if session.id.trim().is_empty() {
            new_id()
        } else {
            session.id.clone()
        };
        let now = chrono::Utc::now().to_rfc3339();

        self.conn.execute(
            "INSERT INTO sessions (
                id, name, description, date, start_time, end_time,
                location, status, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            rusqlite::params![
                id,
                session.name,
                session.description,
                session.date,
                session.start_time,
                session.end_time,
                session.location,
                session.status,
                now.clone(),
                now
            ],
        )?;

        Ok(Session {
            id,
            name: session.name.clone(),
            description: session.description.clone(),
            date: session.date.clone(),
            start_time: session.start_time.clone(),
            end_time: session.end_time.clone(),
            location: session.location.clone(),
            status: session.status.clone(),
            created_at: now.clone(),
            updated_at: Some(now.clone()),
        })
    }

    /// Update an existing session. Preserves the internal ID.
    pub fn update_session(&mut self, session: &Session) -> Result<Session> {
        // Validate required fields
        if session.name.trim().is_empty() {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if session.date.trim().is_empty() {
            return Err(rusqlite::Error::InvalidQuery);
        }
        if session.start_time.trim().is_empty() {
            return Err(rusqlite::Error::InvalidQuery);
        }

        // Check for duplicate session name (excluding this session)
        if self.session_name_exists(&session.name, Some(&session.id))? {
            return Err(rusqlite::Error::InvalidQuery);
        }

        let now = chrono::Utc::now().to_rfc3339();

        self.conn.execute(
            "UPDATE sessions SET
                name = ?1, description = ?2, date = ?3,
                start_time = ?4, end_time = ?5, location = ?6,
                status = ?7, updated_at = ?8
            WHERE id = ?9",
            rusqlite::params![
                session.name,
                session.description,
                session.date,
                session.start_time,
                session.end_time,
                session.location,
                session.status,
                now,
                session.id
            ],
        )?;

        Ok(Session {
            id: session.id.clone(),
            name: session.name.clone(),
            description: session.description.clone(),
            date: session.date.clone(),
            start_time: session.start_time.clone(),
            end_time: session.end_time.clone(),
            location: session.location.clone(),
            status: session.status.clone(),
            created_at: session.created_at.clone(),
            updated_at: Some(now.clone()),
        })
    }

    /// Delete a session. Fails if the session has attendance records.
    pub fn delete_session(&mut self, id: &str) -> Result<()> {
        // Check if session has attendance records (foreign key RESTRICT will handle this,
        // but we give a clearer error message)
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM attendance_records WHERE session_id = ?1",
            [id],
            |row| row.get(0),
        )?;

        if count > 0 {
            return Err(rusqlite::Error::InvalidQuery);
        }

        // Also delete eligibility records for this session
        self.conn.execute(
            "DELETE FROM session_eligibility WHERE session_id = ?1",
            [id],
        )?;

        self.conn.execute(
            "DELETE FROM sessions WHERE id = ?1",
            [id],
        )?;

        Ok(())
    }

    /// Change the status of a session with transition validation.
    pub fn change_session_status(&mut self, id: &str, new_status: &str) -> Result<Session> {
        let session = self.get_session(id)?
            .ok_or_else(|| rusqlite::Error::InvalidQuery)?;

        // Validate transition
        let valid_transition = match session.status.as_str() {
            "Scheduled" => matches!(new_status, "In Progress" | "Cancelled"),
            "In Progress" => matches!(new_status, "Paused" | "Completed"),
            "Paused" => matches!(new_status, "In Progress" | "Completed" | "Cancelled"),
            "Completed" => false,
            "Cancelled" => false,
            _ => false,
        };

        if !valid_transition {
            return Err(rusqlite::Error::InvalidQuery);
        }

        let now = chrono::Utc::now().to_rfc3339();

        self.conn.execute(
            "UPDATE sessions SET status = ?1, updated_at = ?2 WHERE id = ?3",
            rusqlite::params![new_status, now, id],
        )?;

        Ok(Session {
            id: session.id.clone(),
            name: session.name.clone(),
            description: session.description.clone(),
            date: session.date.clone(),
            start_time: session.start_time.clone(),
            end_time: session.end_time.clone(),
            location: session.location.clone(),
            status: new_status.to_string(),
            created_at: session.created_at.clone(),
            updated_at: Some(now.clone()),
        })
    }

    /// Get eligible attendees for a session.
    pub fn get_session_attendees(&mut self, session_id: &str) -> Result<Vec<Attendee>> {
        let mut stmt = self.conn.prepare(
            "SELECT a.id, a.attendee_code, a.full_name, a.email, a.phone,
                    a.organisation, a.department, a.status, a.registration_date,
                    a.created_at, a.updated_at
             FROM attendees a
             INNER JOIN session_eligibility se ON se.attendee_id = a.id
             WHERE se.session_id = ?1
             ORDER BY a.attendee_code",
        )?;

        let rows = stmt.query_map([session_id], |row| {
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
        })?;

        let mut attendees = Vec::new();
        for row in rows {
            attendees.push(row?);
        }
        Ok(attendees)
    }

    /// Set eligibility roster for a session. Replaces existing eligibility records.
    pub fn set_session_attendees(&mut self, session_id: &str, attendee_ids: &[String]) -> Result<()> {
        let tx = self.conn.transaction()?;

        // Delete existing eligibility records
        tx.execute(
            "DELETE FROM session_eligibility WHERE session_id = ?1",
            [session_id],
        )?;

        // Insert new eligibility records
        {
            let mut stmt = tx.prepare(
                "INSERT INTO session_eligibility (session_id, attendee_id)
                 VALUES (?1, ?2)",
            )?;

            for attendee_id in attendee_ids {
                stmt.execute([session_id, attendee_id])?;
            }
        }

        tx.commit()?;
        Ok(())
    }

    // ========================================================================
    // QR Challenge Methods
    // ========================================================================

    /// Get the currently active (In Progress) session, if any.
    /// Returns the most recently started In Progress session.
    pub fn get_active_session(&mut self) -> Result<Option<Session>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, date, start_time, end_time, location,
             status, created_at, updated_at
             FROM sessions
             WHERE status = ?1
             ORDER BY created_at DESC
             LIMIT 1",
        )?;

        let result = stmt.query_row(["In Progress"], |row| {
            Ok(Session {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                date: row.get(3)?,
                start_time: row.get(4)?,
                end_time: row.get(5)?,
                location: row.get(6)?,
                status: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
            })
        });

        match result {
            Ok(session) => Ok(Some(session)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Get or create the current valid QR challenge for a session.
    /// Only works for sessions in the In Progress state.
    pub fn get_qr_challenge(
        &mut self,
        app_handle: &AppHandle,
        session_id: &str,
    ) -> Result<QrChallengeResponse, String> {
        // Verify session exists and is In Progress.
        let session = self.get_session(session_id).map_err(|e| e.to_string())?
            .ok_or_else(|| "Session not found".to_string())?;

        if session.status != "In Progress" {
            return Err(format!(
                "Challenge generation rejected: session '{}' is not In Progress (current: {})",
                session_id, session.status
            ));
        }

        get_or_create_active_challenge(app_handle, session_id)
    }

    /// Get challenge expiry information for a session.
    pub fn get_qr_challenge_expiry(
        &mut self,
        app_handle: &AppHandle,
        session_id: &str,
    ) -> Result<QrChallengeExpiryResponse, String> {
        get_challenge_expiry(app_handle, session_id)
    }

    /// Invalidate all active QR challenges for a session.
    pub fn invalidate_qr_challenges(
        &mut self,
        session_id: &str,
    ) -> Result<QrChallengeInvalidationResponse, String> {
        invalidate_challenges_for_session(&mut self.conn, session_id)
    }

    // ========================================================================
    // Attendance Repository Methods (Step 14)
    // ========================================================================

    /// Get all attendance records for a session, ordered by check-in time descending.
    pub fn get_attendance_records_by_session(
        &mut self,
        session_id: &str,
    ) -> Result<Vec<crate::database::models::AttendanceRecord>, String> {
        let mut stmt = self.conn.prepare(
            "SELECT id, session_id, attendee_id, checked_in_at, checked_out_at, request_id
             FROM attendance_records
             WHERE session_id = ?1
             ORDER BY checked_in_at DESC",
        ).map_err(|e| e.to_string())?;

        let rows = stmt.query_map([session_id], |row| {
            Ok(crate::database::models::AttendanceRecord {
                id: row.get(0)?,
                session_id: row.get(1)?,
                attendee_id: row.get(2)?,
                checked_in_at: row.get(3)?,
                checked_out_at: row.get(4)?,
            })
        }).map_err(|e| e.to_string())?;

        let mut records = Vec::new();
        for row in rows {
            records.push(row.map_err(|e| e.to_string())?);
        }
        Ok(records)
    }

    /// Get all attendance records for an attendee, ordered by check-in time descending.
    pub fn get_attendance_records_by_attendee(
        &mut self,
        attendee_id: &str,
    ) -> Result<Vec<crate::database::models::AttendanceRecord>, String> {
        let mut stmt = self.conn.prepare(
            "SELECT id, session_id, attendee_id, checked_in_at, checked_out_at, request_id
             FROM attendance_records
             WHERE attendee_id = ?1
             ORDER BY checked_in_at DESC",
        ).map_err(|e| e.to_string())?;

        let rows = stmt.query_map([attendee_id], |row| {
            Ok(crate::database::models::AttendanceRecord {
                id: row.get(0)?,
                session_id: row.get(1)?,
                attendee_id: row.get(2)?,
                checked_in_at: row.get(3)?,
                checked_out_at: row.get(4)?,
            })
        }).map_err(|e| e.to_string())?;

        let mut records = Vec::new();
        for row in rows {
            records.push(row.map_err(|e| e.to_string())?);
        }
        Ok(records)
    }

    /// Get attendance statistics for a session.
    ///
    /// Returns (expected, present, absent, rate) where:
    /// - expected: number of eligible attendees
    /// - present: number of distinct attendees with valid attendance records
    /// - absent: expected - present
    /// - rate: present / expected * 100 (0.0 if expected is 0)
    pub fn get_session_attendance_stats(
        &mut self,
        session_id: &str,
    ) -> Result<(i64, i64, i64, f64), String> {
        // Expected attendees from eligibility roster
        let expected: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM session_eligibility WHERE session_id = ?1",
            [session_id],
            |row| row.get(0),
        ).map_err(|e| e.to_string())?;

        // Present attendees from distinct valid attendance records
        let present: i64 = self.conn.query_row(
            "SELECT COUNT(DISTINCT attendee_id) FROM attendance_records WHERE session_id = ?1",
            [session_id],
            |row| row.get(0),
        ).map_err(|e| e.to_string())?;

        let absent = expected - present;
        let rate = if expected > 0 {
            (present as f64 / expected as f64) * 100.0
        } else {
            0.0
        };

        Ok((expected, present, absent, rate))
    }

    /// Get recent check-ins for a session, ordered by check-in time descending.
    pub fn get_recent_checkins(
        &mut self,
        session_id: &str,
        limit: i64,
    ) -> Result<Vec<crate::database::models::AttendanceRecord>, String> {
        let mut stmt = self.conn.prepare(
            "SELECT id, session_id, attendee_id, checked_in_at, checked_out_at, request_id
             FROM attendance_records
             WHERE session_id = ?1
             ORDER BY checked_in_at DESC
             LIMIT ?2",
        ).map_err(|e| e.to_string())?;

        let rows = stmt.query_map((session_id, limit), |row| {
            Ok(crate::database::models::AttendanceRecord {
                id: row.get(0)?,
                session_id: row.get(1)?,
                attendee_id: row.get(2)?,
                checked_in_at: row.get(3)?,
                checked_out_at: row.get(4)?,
            })
        }).map_err(|e| e.to_string())?;

        let mut records = Vec::new();
        for row in rows {
            records.push(row.map_err(|e| e.to_string())?);
        }
        Ok(records)
    }

    /// Get eligible attendees who have not checked in for a session.
    pub fn get_eligible_not_checked_in(
        &mut self,
        session_id: &str,
    ) -> Result<Vec<crate::database::models::Attendee>, String> {
        let mut stmt = self.conn.prepare(
            "SELECT a.id, a.attendee_code, a.full_name, a.email, a.phone,
                    a.organisation, a.department, a.status, a.registration_date,
                    a.created_at, a.updated_at
             FROM attendees a
             INNER JOIN session_eligibility se ON se.attendee_id = a.id
             WHERE se.session_id = ?1
             AND NOT EXISTS (
                 SELECT 1 FROM attendance_records ar
                 WHERE ar.session_id = ?1 AND ar.attendee_id = a.id
             )
             ORDER BY a.attendee_code",
        ).map_err(|e| e.to_string())?;

        let rows = stmt.query_map([session_id], |row| {
            Ok(crate::database::models::Attendee {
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
        }).map_err(|e| e.to_string())?;

        let mut attendees = Vec::new();
        for row in rows {
            attendees.push(row.map_err(|e| e.to_string())?);
        }
        Ok(attendees)
    }
}
