use crate::database::connection::FromRow;
use crate::database::models::{Attendee, new_id};
use rusqlite::{Connection, Result, Row, TransactionBehavior, params};
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
pub struct SectionInput {
    pub name: String,
    pub code: String,
    pub description: String,
    pub registration_fields: Option<Vec<RegistrationField>>,
}

#[derive(Serialize)]
pub struct Section {
    pub id: String,
    pub name: String,
    pub code: String,
    pub description: String,
    pub attendee_count: i64,
    pub active_session_id: Option<String>,
    pub active_session_name: Option<String>,
    pub active_session_status: Option<String>,
    pub last_session_date: Option<String>,
    pub registration_fields: Option<Vec<RegistrationField>>,
}

pub fn migrate(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    tx.execute_batch(
        "CREATE TABLE sections (
            id TEXT PRIMARY KEY NOT NULL,
            name TEXT NOT NULL CHECK (length(trim(name)) > 0),
            code TEXT NOT NULL,
            description TEXT NOT NULL
         );
         CREATE TABLE section_attendees (
            section_id TEXT NOT NULL REFERENCES sections(id) ON DELETE CASCADE,
            attendee_id TEXT NOT NULL REFERENCES attendees(id) ON DELETE CASCADE,
            PRIMARY KEY(section_id, attendee_id)
         );
         ALTER TABLE sessions ADD COLUMN section_id TEXT REFERENCES sections(id);
         CREATE INDEX idx_sessions_section ON sessions(section_id);",
    )?;
    tx.execute_batch(
        "INSERT INTO sections (id, name, code, description)
         SELECT 'existing-records', 'Existing records', '', ''
         WHERE EXISTS (SELECT 1 FROM attendees) OR EXISTS (SELECT 1 FROM sessions);
         INSERT INTO section_attendees (section_id, attendee_id)
         SELECT 'existing-records', id FROM attendees;
         UPDATE sessions SET section_id = 'existing-records';",
    )?;
    tx.execute(
        "INSERT INTO schema_version (version, applied_at) VALUES (8, ?1)",
        [chrono::Utc::now().to_rfc3339()],
    )?;
    tx.commit()
}

pub fn list(conn: &Connection) -> Result<Vec<Section>> {
    let mut query = conn.prepare(
        "SELECT s.id, s.name, s.code, s.description,
            (SELECT COUNT(*) FROM section_attendees WHERE section_id = s.id),
            live.id, live.name, live.status,
            (SELECT MAX(date) FROM sessions WHERE section_id = s.id AND status IN ('In Progress', 'Paused', 'Completed')),
            s.registration_fields
         FROM sections s
         LEFT JOIN sessions live ON live.id = (
             SELECT id FROM sessions WHERE section_id = s.id AND status IN ('In Progress', 'Paused')
             ORDER BY (status = 'In Progress') DESC, updated_at DESC, id DESC LIMIT 1
         )
         ORDER BY s.name COLLATE NOCASE, s.id",
    )?;
    query
        .query_map([], |row| {
            Ok(Section {
                id: row.get(0)?,
                name: row.get(1)?,
                code: row.get(2)?,
                description: row.get(3)?,
                attendee_count: row.get(4)?,
                active_session_id: row.get(5)?,
                active_session_name: row.get(6)?,
                active_session_status: row.get(7)?,
                last_session_date: row.get(8)?,
                registration_fields: read_registration_fields(row, 9)?,
            })
        })?
        .collect()
}

pub fn count_unique_attendees(conn: &Connection) -> Result<i64> {
    conn.query_row("SELECT COUNT(DISTINCT attendee_id) FROM section_attendees", [], |row| row.get(0))
}

pub fn save(
    conn: &Connection,
    id: Option<String>,
    input: SectionInput,
) -> std::result::Result<String, String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err("Enter a section name.".into());
    }
    let fields = input.registration_fields.map(|picked| {
        RegistrationField::ALL.into_iter().filter(|field| picked.contains(field)).collect::<Vec<_>>()
    });
    let stored = fields.as_ref().map(serde_json::to_string).transpose().map_err(|err| err.to_string())?;
    if let Some(id) = id {
        let updated = conn.execute(
            "UPDATE sections SET name = ?2, code = ?3, description = ?4, registration_fields = ?5 WHERE id = ?1",
            params![id, name, input.code.trim(), input.description.trim(), stored],
        ).map_err(|err| err.to_string())?;
        return if updated == 0 { Err("This section no longer exists.".into()) } else { Ok(id) };
    }

    let id = new_id();
    conn.execute(
        "INSERT INTO sections (id, name, code, description, registration_fields) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![id, name, input.code.trim(), input.description.trim(), stored],
    ).map_err(|err| err.to_string())?;
    Ok(id)
}

pub fn delete(conn: &mut Connection, section_id: &str) -> std::result::Result<(), String> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(|err| err.to_string())?;
    let has_sessions: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sessions WHERE section_id = ?1)",
        [section_id],
        |row| row.get(0),
    ).map_err(|err| err.to_string())?;
    if has_sessions {
        return Err("This section has sessions. Deleting it would remove its session history.".into());
    }

    // The foreign key removes roster memberships while keeping the attendee records.
    tx.execute("DELETE FROM sections WHERE id = ?1", [section_id]).map_err(|err| err.to_string())?;
    tx.commit().map_err(|err| err.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegistrationField {
    AttendeeId,
    Email,
    Phone,
    Organisation,
    Department,
}

impl RegistrationField {
    const ALL: [Self; 5] = [Self::AttendeeId, Self::Email, Self::Phone, Self::Organisation, Self::Department];

    fn label(self) -> &'static str {
        match self {
            Self::AttendeeId => "Attendee ID",
            Self::Email => "Email",
            Self::Phone => "Phone number",
            Self::Organisation => "Organisation",
            Self::Department => "Department or group",
        }
    }
}

fn read_registration_fields(row: &Row<'_>, index: usize) -> Result<Option<Vec<RegistrationField>>> {
    let stored: Option<String> = row.get(index)?;
    stored.as_deref().map(|json| serde_json::from_str(json).map_err(|err| {
        rusqlite::Error::FromSqlConversionFailure(index, rusqlite::types::Type::Text, Box::new(err))
    })).transpose()
}

/// None denotes the original registration form; an empty list collects only the name.
pub fn registration_fields(conn: &Connection, section_id: &str) -> Result<Option<Vec<RegistrationField>>> {
    conn.query_row("SELECT registration_fields FROM sections WHERE id = ?1", [section_id], |row| {
        read_registration_fields(row, 0)
    })
}

pub fn validate_registration<'a>(
    fields: &[RegistrationField],
    value: impl Fn(RegistrationField) -> &'a str,
) -> std::result::Result<(), String> {
    for field in fields {
        let entry = value(*field).trim();
        if entry.is_empty() {
            return Err(format!("{} is required for this section.", field.label()));
        }
        if *field == RegistrationField::Email
            && (entry.contains(char::is_whitespace) || !entry.split_once('@').is_some_and(|(local, domain)| {
                !local.is_empty() && !domain.is_empty() && !domain.contains('@')
            }))
        {
            return Err("Enter a valid email address.".into());
        }
    }
    Ok(())
}

pub fn apply_registration_fields(attendee: &mut Attendee, fields: &[RegistrationField]) -> std::result::Result<(), String> {
    use RegistrationField::*;
    validate_registration(fields, |field| match field {
        AttendeeId => &attendee.attendee_code,
        Email => &attendee.email,
        Phone => attendee.phone.as_deref().unwrap_or(""),
        Organisation => attendee.organisation.as_deref().unwrap_or(""),
        Department => attendee.department.as_deref().unwrap_or(""),
    })?;
    if !fields.contains(&AttendeeId) { attendee.attendee_code.clear(); }
    if !fields.contains(&Email) { attendee.email.clear(); }
    if !fields.contains(&Phone) { attendee.phone = None; }
    if !fields.contains(&Organisation) { attendee.organisation = None; }
    if !fields.contains(&Department) { attendee.department = None; }
    Ok(())
}

#[derive(Serialize)]
pub struct RosterEntry {
    pub attendee: Attendee,
    pub enrolled: bool,
}

pub fn roster(conn: &Connection, section_id: &str) -> Result<Vec<RosterEntry>> {
    let mut stmt = conn.prepare(
        "SELECT a.id, a.attendee_code, a.full_name, a.email, a.phone, a.organisation,
          a.department, a.status, a.registration_date, a.created_at, a.updated_at,
          EXISTS(SELECT 1 FROM attendee_devices d WHERE d.attendee_id = a.id AND d.is_active = 1)
         FROM section_attendees sa JOIN attendees a ON a.id = sa.attendee_id
         WHERE sa.section_id = ?1 ORDER BY a.full_name COLLATE NOCASE, a.id",
    )?;
    stmt.query_map([section_id], |row: &Row<'_>| {
        Ok(RosterEntry {
            attendee: <Row<'_> as FromRow<Attendee>>::from_row(row)?,
            enrolled: row.get(11)?,
        })
    })?
    .collect()
}
