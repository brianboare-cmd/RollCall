use crate::database::connection::{FromRow, open_db};
use crate::database::models::Attendee;
use crate::database::models::Session;
use crate::database::models::new_id;
use crate::database::qr_challenge::{
    get_challenge_expiry, get_or_create_active_challenge, invalidate_challenges_for_session,
    QrChallengeExpiryResponse, QrChallengeInvalidationResponse, QrChallengeResponse,
};
use crate::database::session_location::SessionLocation;
use rusqlite::Connection;
use rusqlite::{OptionalExtension, TransactionBehavior};
use rusqlite::Result;
use serde::Deserialize;
use tauri::AppHandle;

/// Repository for attendance session database operations.
pub struct SessionRepository {
    pub(crate) conn: Connection,
}

#[derive(Deserialize)]
pub struct SessionSetup {
    pub location: Option<SessionLocation>,
    pub attendee_ids: Option<Vec<String>>,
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
        self.list_sessions_in_section(None)
    }

    pub fn list_sessions_in_section(&mut self, section: Option<&str>) -> Result<Vec<Session>> {
        let sql = if section.is_some() {
            "SELECT id, name, description, date, start_time, end_time, location, status, created_at, updated_at, expected_attendees
             FROM sessions WHERE section_id = ?1 ORDER BY date DESC, start_time DESC"
        } else {
            "SELECT id, name, description, date, start_time, end_time, location, status, created_at, updated_at, expected_attendees
             FROM sessions ORDER BY date DESC, start_time DESC"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(section), |row| {
            rusqlite::Row::from_row(row)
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
             status, created_at, updated_at, expected_attendees
             FROM sessions WHERE id = ?1",
        )?;

        let result = stmt.query_row([id], |row| {
            rusqlite::Row::from_row(row)
        });

        match result {
            Ok(session) => Ok(Some(session)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Check if a session with the given name already exists (excluding a given ID).
    fn session_name_exists(conn: &Connection, name: &str, exclude_id: Option<&str>, section: Option<&str>) -> Result<bool> {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sessions WHERE name = ?1
              AND (?2 IS NULL OR id != ?2) AND section_id IS ?3)",
            rusqlite::params![name, exclude_id, section],
            |row| row.get(0),
        )
    }

    /// Create a new session.
    pub fn create_session(&mut self, session: &Session) -> Result<Session> {
        self.create_session_in_section(session, None)
    }

    pub fn create_session_in_section(&mut self, session: &Session, section: Option<&str>) -> Result<Session> {
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let saved = Self::insert_session(&tx, session, section)?;
        tx.commit()?;
        Ok(saved)
    }

    fn insert_session(conn: &Connection, session: &Session, section: Option<&str>) -> Result<Session> {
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
        if Self::session_name_exists(conn, &session.name, None, section)? {
            return Err(rusqlite::Error::InvalidQuery);
        }

        let id = if session.id.trim().is_empty() {
            new_id()
        } else {
            session.id.clone()
        };
        let now = chrono::Utc::now().to_rfc3339();

        conn.execute(
            "INSERT INTO sessions (
                id, name, description, date, start_time, end_time,
                location, status, created_at, updated_at, expected_attendees
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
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
                now,
                session.expected_attendees
            ],
        )?;

        if let Some(section) = section {
            conn.execute("UPDATE sessions SET section_id = ?1 WHERE id = ?2", rusqlite::params![section, id])?;
            Self::replace_section_eligibility(conn, &id, section, None)?;
        }

        Ok(Session {
            id,
            name: session.name.clone(),
            description: session.description.clone(),
            date: session.date.clone(),
            start_time: session.start_time.clone(),
            end_time: session.end_time.clone(),
            location: session.location.clone(),
            expected_attendees: session.expected_attendees,
            status: session.status.clone(),
            created_at: now.clone(),
            updated_at: Some(now.clone()),
        })
    }

    /// Update an existing session. Preserves the internal ID.
    pub fn update_session(&mut self, session: &Session) -> Result<Session> {
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let saved = Self::write_session_edit(&tx, session)?;
        tx.commit()?;
        Ok(saved)
    }

    fn write_session_edit(conn: &Connection, session: &Session) -> Result<Session> {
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
        let section: Option<String> = conn.query_row(
            "SELECT section_id FROM sessions WHERE id = ?1", [&session.id], |row| row.get(0),
        )?;
        if Self::session_name_exists(conn, &session.name, Some(&session.id), section.as_deref())? {
            return Err(rusqlite::Error::InvalidQuery);
        }

        let now = chrono::Utc::now().to_rfc3339();

        conn.execute(
            "UPDATE sessions SET
                name = ?1, description = ?2, date = ?3,
                start_time = ?4, end_time = ?5, location = ?6,
                status = ?7, updated_at = ?8, expected_attendees = ?10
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
                session.id,
                session.expected_attendees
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
            expected_attendees: session.expected_attendees,
            status: session.status.clone(),
            created_at: session.created_at.clone(),
            updated_at: Some(now.clone()),
        })
    }

    pub fn save_with_setup(
        &mut self, session: &Session, section: Option<&str>, editing: bool, setup: &SessionSetup,
    ) -> Result<Session, String> {
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|err| err.to_string())?;
        let saved = if editing {
            let status: String = tx.query_row("SELECT status FROM sessions WHERE id = ?1", [&session.id], |row| row.get(0))
                .map_err(|err| err.to_string())?;
            if status != session.status {
                return Err("The session status changed. Reopen Edit session to see the current settings.".into());
            }
            Self::write_session_edit(&tx, session)
        } else {
            Self::insert_session(&tx, session, section)
        }.map_err(|err| err.to_string())?;

        SessionLocation::replace(&tx, &saved.id, setup.location.as_ref())?;
        if saved.status == "Scheduled" {
            let section_id: Option<String> = tx.query_row(
                "SELECT section_id FROM sessions WHERE id = ?1", [&saved.id], |row| row.get(0),
            ).map_err(|err| err.to_string())?;
            if let Some(section_id) = section_id {
                Self::replace_section_eligibility(&tx, &saved.id, &section_id, setup.attendee_ids.as_deref())
                    .map_err(|_| "An attendee is no longer active in this section. Reopen the session form.".to_owned())?;
                tx.execute("UPDATE sessions SET eligibility_customized = ?2 WHERE id = ?1",
                    rusqlite::params![saved.id, setup.attendee_ids.is_some()]).map_err(|err| err.to_string())?;
            }
        }
        tx.commit().map_err(|err| err.to_string())?;
        Ok(saved)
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
            expected_attendees: session.expected_attendees,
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

        let frozen: bool = tx.query_row(
            "SELECT section_id IS NOT NULL AND status != 'Scheduled' FROM sessions WHERE id = ?1",
            [session_id],
            |row| row.get(0),
        )?;
        if frozen {
            return Err(rusqlite::Error::InvalidQuery);
        }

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

    pub fn get_session_eligibility_selection(&self, session_id: &str) -> Result<Option<Vec<String>>> {
        let customized: bool = self.conn.query_row(
            "SELECT eligibility_customized FROM sessions WHERE id = ?1", [session_id], |row| row.get(0),
        )?;
        if !customized {
            return Ok(None);
        }
        let mut query = self.conn.prepare("SELECT attendee_id FROM session_eligibility WHERE session_id = ?1")?;
        let ids = query.query_map([session_id], |row| row.get(0))?.collect::<Result<Vec<String>>>()?;
        Ok(Some(ids))
    }

    fn replace_section_eligibility(
        conn: &Connection, session_id: &str, section_id: &str, attendee_ids: Option<&[String]>,
    ) -> Result<()> {
        conn.execute("DELETE FROM session_eligibility WHERE session_id = ?1", [session_id])?;
        if let Some(ids) = attendee_ids {
            let mut insert = conn.prepare(
                "INSERT INTO session_eligibility (session_id, attendee_id)
                 SELECT ?1, a.id FROM section_attendees sa JOIN attendees a ON a.id = sa.attendee_id
                 WHERE sa.section_id = ?2 AND a.id = ?3 AND a.status = 'Active'",
            )?;
            for attendee_id in ids {
                if insert.execute(rusqlite::params![session_id, section_id, attendee_id])? == 0 {
                    return Err(rusqlite::Error::InvalidQuery);
                }
            }
        } else {
            conn.execute(
                "INSERT INTO session_eligibility (session_id, attendee_id)
                 SELECT ?1, a.id FROM section_attendees sa JOIN attendees a ON a.id = sa.attendee_id
                 WHERE sa.section_id = ?2 AND a.status = 'Active'",
                rusqlite::params![session_id, section_id],
            )?;
        }
        Ok(())
    }

    pub fn start_section_session(&mut self, session_id: &str) -> Result<(), String> {
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|err| err.to_string())?;
        let setup: Option<(String, bool)> = tx.query_row(
            "SELECT section_id, eligibility_customized FROM sessions
             WHERE id = ?1 AND status = 'Scheduled' AND section_id IS NOT NULL",
            [session_id], |row| Ok((row.get(0)?, row.get(1)?)),
        ).optional().map_err(|err| err.to_string())?;
        let (section_id, customized) = setup.ok_or("This session is no longer scheduled.")?;
        if customized {
            tx.execute(
                "DELETE FROM session_eligibility WHERE session_id = ?1 AND NOT EXISTS (
                    SELECT 1 FROM section_attendees sa JOIN attendees a ON a.id = sa.attendee_id
                    WHERE sa.section_id = ?2 AND sa.attendee_id = session_eligibility.attendee_id AND a.status = 'Active'
                )",
                rusqlite::params![session_id, section_id],
            ).map_err(|err| err.to_string())?;
        } else {
            Self::replace_section_eligibility(&tx, session_id, &section_id, None).map_err(|err| err.to_string())?;
        }
        tx.execute(
            "UPDATE sessions SET status = 'In Progress', updated_at = ?2 WHERE id = ?1",
            rusqlite::params![session_id, chrono::Utc::now().to_rfc3339()],
        ).map_err(|err| err.to_string())?;
        tx.commit().map_err(|err| err.to_string())
    }

    /// Get the currently active (In Progress) session, if any.
    /// Returns the most recently started In Progress session.
    pub fn get_active_session(&mut self) -> Result<Option<Session>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, description, date, start_time, end_time, location,
             status, created_at, updated_at, expected_attendees
             FROM sessions
             WHERE status = ?1
             ORDER BY created_at DESC
             LIMIT 1",
        )?;

        let result = stmt.query_row(["In Progress"], |row| {
            rusqlite::Row::from_row(row)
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

    /// Record an operator check-in against the frozen roster of a running section session.
    /// A repeated click or concurrent verified check-in leaves the first record intact.
    pub fn record_manual_checkin(
        &mut self, session_id: &str, attendee_id: &str,
    ) -> Result<bool, String> {
        use rusqlite::TransactionBehavior;
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|err| err.to_string())?;
        let running: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM sessions
             WHERE id = ?1 AND section_id IS NOT NULL AND status = 'In Progress')",
            [session_id], |row| row.get(0),
        ).map_err(|err| err.to_string())?;
        if !running {
            return Err("Manual check-in is available only while this session is in progress.".into());
        }
        let eligible: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM session_eligibility WHERE session_id = ?1 AND attendee_id = ?2)",
            [session_id, attendee_id], |row| row.get(0),
        ).map_err(|err| err.to_string())?;
        if !eligible {
            return Err("This attendee is not on the saved eligibility list for this session.".into());
        }
        let added = tx.execute(
            "INSERT INTO attendance_records (id, session_id, attendee_id, checked_in_at, source)
             VALUES (?1, ?2, ?3, ?4, 'manual')
             ON CONFLICT(session_id, attendee_id) DO NOTHING",
            rusqlite::params![new_id(), session_id, attendee_id, chrono::Utc::now().to_rfc3339()],
        ).map_err(|err| err.to_string())?;
        tx.commit().map_err(|err| err.to_string())?;
        Ok(added == 1)
    }

    /// Get all attendance records for a session, ordered by check-in time descending.
    pub fn get_attendance_records_by_session(
        &mut self,
        session_id: &str,
    ) -> Result<Vec<crate::database::models::AttendanceRecord>, String> {
        let mut stmt = self.conn.prepare(
            "SELECT ar.id, ar.session_id, ar.attendee_id, ar.checked_in_at, ar.checked_out_at, ar.source, a.full_name
             FROM attendance_records ar JOIN attendees a ON a.id = ar.attendee_id
             WHERE ar.session_id = ?1
             ORDER BY ar.checked_in_at DESC",
        ).map_err(|e| e.to_string())?;

        let rows = stmt.query_map([session_id], |row| {
            rusqlite::Row::from_row(row)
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
            "SELECT ar.id, ar.session_id, ar.attendee_id, ar.checked_in_at, ar.checked_out_at, ar.source, a.full_name
             FROM attendance_records ar JOIN attendees a ON a.id = ar.attendee_id
             WHERE ar.attendee_id = ?1
             ORDER BY ar.checked_in_at DESC",
        ).map_err(|e| e.to_string())?;

        let rows = stmt.query_map([attendee_id], |row| {
            rusqlite::Row::from_row(row)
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
            "SELECT ar.id, ar.session_id, ar.attendee_id, ar.checked_in_at, ar.checked_out_at, ar.source, a.full_name
             FROM attendance_records ar JOIN attendees a ON a.id = ar.attendee_id
             WHERE ar.session_id = ?1
             ORDER BY ar.checked_in_at DESC
             LIMIT ?2",
        ).map_err(|e| e.to_string())?;

        let rows = stmt.query_map((session_id, limit), |row| {
            rusqlite::Row::from_row(row)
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
