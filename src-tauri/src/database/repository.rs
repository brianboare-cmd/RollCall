use crate::database::connection::open_db;
use crate::database::models::Attendee;
use crate::database::models::new_id;
use crate::database::sections::{self, RegistrationField};
use rusqlite::Connection;
use rusqlite::Result;
use std::collections::HashSet;
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use tauri::AppHandle;

/// Repository for attendee database operations.
pub struct AttendeeRepository {
    pub(crate) conn: Connection,
}

impl AttendeeRepository {
    pub fn new(app_handle: &AppHandle) -> Result<Self> {
        let conn = open_db(app_handle)?;
        Ok(Self { conn })
    }

    /// Create a repository from an existing connection (for testing).
    pub fn from_connection(conn: Connection) -> Self {
        Self { conn }
    }

    /// List all attendees, ordered by attendee_code.
    pub fn list_attendees(&mut self) -> Result<Vec<Attendee>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, attendee_code, full_name, email, phone, organisation,
             department, status, registration_date, created_at, updated_at
             FROM attendees ORDER BY attendee_code",
        )?;

        let rows = stmt.query_map([], |row| {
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

    /// Get a single attendee by ID.
    pub fn get_attendee(&mut self, id: &str) -> Result<Option<Attendee>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, attendee_code, full_name, email, phone, organisation,
             department, status, registration_date, created_at, updated_at
             FROM attendees WHERE id = ?1",
        )?;

        let result = stmt.query_row([id], |row| {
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
        });

        match result {
            Ok(attendee) => Ok(Some(attendee)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Check if an attendee code already exists (excluding a given ID for updates).
    fn attendee_code_exists(&mut self, code: &str, exclude_id: Option<&str>) -> Result<bool> {
        let (sql, params): (&str, Vec<String>) = match exclude_id {
            Some(id) => (
                "SELECT COUNT(*) FROM attendees WHERE attendee_code = ?1 AND id != ?2",
                vec![code.to_string(), id.to_string()],
            ),
            None => (
                "SELECT COUNT(*) FROM attendees WHERE attendee_code = ?1",
                vec![code.to_string()],
            ),
        };

        let mut stmt = self.conn.prepare(sql)?;
        let params: Vec<&dyn rusqlite::ToSql> = params.iter().map(|s| s as &dyn rusqlite::ToSql).collect();
        let count: i64 = stmt.query_row(params.as_slice(), |row| row.get(0))?;
        Ok(count > 0)
    }

    /// Create a new attendee. Generates a UUID and attendee code.
    pub fn create_attendee(&mut self, attendee: &Attendee) -> Result<Attendee> {
        self.create_attendee_in_section(attendee, None)
    }

    pub fn create_attendee_in_section(&mut self, attendee: &Attendee, section: Option<&str>) -> Result<Attendee> {
        // Validate required fields
        if attendee.full_name.trim().is_empty() {
            return Err(rusqlite::Error::InvalidQuery);
        }

        // Generate attendee code if not provided
        let attendee_code = if attendee.attendee_code.trim().is_empty() {
            self.generate_next_attendee_code()?
        } else {
            // Check for duplicate
            if self.attendee_code_exists(&attendee.attendee_code, None)? {
                return Err(rusqlite::Error::InvalidQuery);
            }
            attendee.attendee_code.clone()
        };

        let id = if attendee.id.trim().is_empty() {
            new_id()
        } else {
            attendee.id.clone()
        };
        let now = chrono::Utc::now().to_rfc3339();

        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO attendees (
                id, attendee_code, full_name, email, phone, organisation,
                department, status, registration_date, created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            rusqlite::params![
                id,
                attendee_code,
                attendee.full_name,
                attendee.email,
                attendee.phone,
                attendee.organisation,
                attendee.department,
                attendee.status,
                attendee.registration_date,
                now.clone(),
                now
            ],
        )?;

        if let Some(section) = section {
            tx.execute("INSERT INTO section_attendees VALUES (?1, ?2)", rusqlite::params![section, id])?;
        }
        tx.commit()?;

        Ok(Attendee {
            id,
            attendee_code,
            full_name: attendee.full_name.clone(),
            email: attendee.email.clone(),
            phone: attendee.phone.clone(),
            organisation: attendee.organisation.clone(),
            department: attendee.department.clone(),
            status: attendee.status.clone(),
            registration_date: attendee.registration_date.clone(),
            created_at: now.clone(),
            updated_at: Some(now.clone()),
        })
    }

    /// Update an existing attendee. Preserves the internal ID.
    pub fn update_attendee(&mut self, attendee: &Attendee) -> Result<Attendee> {
        // Validate required fields
        if attendee.full_name.trim().is_empty() {
            return Err(rusqlite::Error::InvalidQuery);
        }

        // Check for duplicate attendee code (excluding this attendee)
        if self.attendee_code_exists(&attendee.attendee_code, Some(&attendee.id))? {
            return Err(rusqlite::Error::InvalidQuery);
        }

        let now = chrono::Utc::now().to_rfc3339();

        self.conn.execute(
            "UPDATE attendees SET
                full_name = ?1, email = ?2, phone = ?3, organisation = ?4,
                department = ?5, status = ?6, registration_date = ?7,
                updated_at = ?8
            WHERE id = ?9",
            rusqlite::params![
                attendee.full_name,
                attendee.email,
                attendee.phone,
                attendee.organisation,
                attendee.department,
                attendee.status,
                attendee.registration_date,
                now,
                attendee.id
            ],
        )?;

        Ok(Attendee {
            id: attendee.id.clone(),
            full_name: attendee.full_name.clone(),
            email: attendee.email.clone(),
            phone: attendee.phone.clone(),
            organisation: attendee.organisation.clone(),
            department: attendee.department.clone(),
            status: attendee.status.clone(),
            registration_date: attendee.registration_date.clone(),
            created_at: attendee.created_at.clone(),
            updated_at: Some(now.clone()),
            attendee_code: attendee.attendee_code.clone(),
        })
    }

    /// Protect both checked-in and absent attendees in saved session rosters.
    pub fn delete_attendee(&mut self, id: &str) -> Result<()> {
        let tx = self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
        let protected: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM attendance_records WHERE attendee_id = ?1)
                OR EXISTS(SELECT 1 FROM session_eligibility se JOIN sessions s ON s.id = se.session_id
                          WHERE se.attendee_id = ?1 AND s.status IN ('In Progress', 'Paused', 'Completed'))",
            [id], |row| row.get(0),
        )?;
        if protected {
            return Err(rusqlite::Error::InvalidQuery);
        }
        tx.execute("DELETE FROM attendees WHERE id = ?1", [id])?;
        tx.commit()
    }

    /// Generate the next attendee code (e.g., ATT-1013) based on existing codes.
    fn generate_next_attendee_code(&mut self) -> Result<String> {
        let next = Self::next_attendee_number(&self.conn)?;
        Ok(format!("ATT-{next:04}"))
    }

    fn next_attendee_number(conn: &Connection) -> Result<i64> {
        conn.query_row(
            "SELECT MAX(1000, COALESCE(MAX(CAST(SUBSTR(attendee_code, 5) AS INTEGER)), 0)) + 1
             FROM attendees WHERE attendee_code GLOB 'ATT-[0-9]*'
             AND SUBSTR(attendee_code, 5) NOT GLOB '*[^0-9]*'",
            [], |row| row.get(0),
        )
    }
}

// ============================================================================
// CSV Import/Export Models (module level)
// ============================================================================

/// Raw input record from a CSV row.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CsvAttendeeInput {
    pub full_name: Option<String>,
    pub attendee_id: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub organisation: Option<String>,
    pub department: Option<String>,
    pub status: Option<String>,
}

impl CsvAttendeeInput {
    fn apply_registration_fields(&mut self, fields: &[RegistrationField]) -> std::result::Result<(), String> {
        use RegistrationField::*;
        sections::validate_registration(fields, |field| match field {
            AttendeeId => self.attendee_id.as_deref().unwrap_or(""),
            Email => self.email.as_deref().unwrap_or(""),
            Phone => self.phone.as_deref().unwrap_or(""),
            Organisation => self.organisation.as_deref().unwrap_or(""),
            Department => self.department.as_deref().unwrap_or(""),
        })?;
        if !fields.contains(&AttendeeId) { self.attendee_id = None; }
        if !fields.contains(&Email) { self.email = None; }
        if !fields.contains(&Phone) { self.phone = None; }
        if !fields.contains(&Organisation) { self.organisation = None; }
        if !fields.contains(&Department) { self.department = None; }
        Ok(())
    }
}

/// A record that passed validation.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ValidatedRecord {
    pub row_number: usize,
    pub full_name: String,
    pub attendee_code: String,
    pub email: String,
    pub phone: Option<String>,
    pub organisation: Option<String>,
    pub department: Option<String>,
    pub status: String,
    pub is_duplicate: bool,
    pub duplicate_type: Option<String>,
}

/// A record that failed validation.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct InvalidRecord {
    pub row_number: usize,
    pub errors: Vec<String>,
    pub raw_data: CsvAttendeeInput,
}

/// Preview of CSV import results (no database changes).
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct CsvImportPreview {
    pub total_records: usize,
    pub valid_records: Vec<ValidatedRecord>,
    pub invalid_records: Vec<InvalidRecord>,
    pub duplicate_records: Vec<ValidatedRecord>,
}

/// Summary of a completed CSV import.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ImportSummary {
    pub imported: usize,
    pub updated: usize,
    pub skipped: usize,
    pub errors: usize,
    pub details: Vec<String>,
}

impl AttendeeRepository {
    /// Build a case-insensitive header map from CSV headers.
    /// Maps normalized (lowercase, trimmed) header names to column index.
    fn build_header_map(headers: &csv::StringRecord) -> std::collections::HashMap<String, usize> {
        let mut map = std::collections::HashMap::new();
        for (index, header) in headers.iter().enumerate() {
            let normalized = header.trim().to_lowercase();
            map.insert(normalized, index);
        }
        map
    }

    /// Map a CSV row to a CsvAttendeeInput using the header map.
    fn map_row_to_input(row: &csv::StringRecord, header_map: &std::collections::HashMap<String, usize>) -> CsvAttendeeInput {
        let get = |key: &str| {
            header_map.get(key).and_then(|&idx| row.get(idx)).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
        };

        CsvAttendeeInput {
            full_name: get("full name"),
            attendee_id: get("attendee id"),
            email: get("email"),
            phone: get("phone").or_else(|| get("phone number")).or_else(|| get("contact number")),
            organisation: get("organisation").or_else(|| get("organization")),
            department: get("department").or_else(|| get("department or group")),
            status: get("status"),
        }
    }

    /// Strip UTF-8 BOM from the beginning of a string if present.
    fn strip_bom(content: &str) -> &str {
        content.strip_prefix('\u{FEFF}').unwrap_or(content)
    }

    /// Preview a CSV import without modifying the database.
    /// Reads the file, parses and validates all records, returns a preview.
    pub fn preview_csv_import(&mut self, file_path: &str) -> std::result::Result<CsvImportPreview, String> {
        self.preview_csv_import_in_section(file_path, None)
    }

    pub fn preview_csv_import_in_section(&mut self, file_path: &str, section: Option<&str>) -> std::result::Result<CsvImportPreview, String> {
        let fields = section.map(|id| sections::registration_fields(&self.conn, id)).transpose().map_err(|err| err.to_string())?.flatten();
        let path = Path::new(file_path);
        let file = File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;
        let mut content = String::new();
        std::io::Read::read_to_string(&mut BufReader::new(file), &mut content)
            .map_err(|e| format!("Failed to read file: {}", e))?;
        let content = Self::strip_bom(&content);

        let mut csv_reader = csv::ReaderBuilder::new()
            .flexible(true)
            .from_reader(content.as_bytes());

        let headers = csv_reader.headers().map_err(|e| format!("CSV header error: {}", e))?;
        let header_map = Self::build_header_map(&headers);

        if !header_map.contains_key("full name") {
            return Err("Missing required column: Full Name".to_string());
        }

        let mut valid_records = Vec::new();
        let mut invalid_records = Vec::new();
        let mut duplicate_records = Vec::new();
        let mut seen_codes: HashSet<String> = HashSet::new();
        let mut total = 0;

        for (row_index, result) in csv_reader.records().enumerate() {
            let row = result.map_err(|e| format!("CSV parse error at row {}: {}", row_index + 2, e))?;
            total += 1;
            let row_number = row_index + 2;

            let mut input = Self::map_row_to_input(&row, &header_map);
            let mut errors = Vec::new();
            if let Some(fields) = &fields {
                if let Err(reason) = input.apply_registration_fields(fields) { errors.push(reason); }
            }

            let full_name = input.full_name.as_deref().unwrap_or("").trim();
            if full_name.is_empty() {
                errors.push("Full Name is required".to_string());
            }

            if !errors.is_empty() {
                invalid_records.push(InvalidRecord { row_number, errors, raw_data: input });
                continue;
            }

            let attendee_code_input = input.attendee_id.as_deref().unwrap_or("").trim();
            let attendee_code = if attendee_code_input.is_empty() {
                None
            } else {
                Some(attendee_code_input.to_string())
            };

            let email = input.email.as_deref().unwrap_or("").trim().to_string();
            let status = input.status.as_deref().unwrap_or("Active").trim();
            let status = match status {
                "Active" | "Inactive" => status.to_string(),
                _ => "Active".to_string(),
            };

            if let Some(code) = &attendee_code {
                if seen_codes.contains(code) {
                    duplicate_records.push(ValidatedRecord {
                        row_number,
                        full_name: full_name.to_string(),
                        attendee_code: code.clone(),
                        email,
                        phone: input.phone.clone(),
                        organisation: input.organisation.clone(),
                        department: input.department.clone(),
                        status,
                        is_duplicate: true,
                        duplicate_type: Some("within_file".to_string()),
                    });
                    continue;
                }
                seen_codes.insert(code.clone());
            }

            if let Some(code) = &attendee_code {
                let exists = self.attendee_code_exists(code, None).map_err(|e| e.to_string())?;
                if exists {
                    duplicate_records.push(ValidatedRecord {
                        row_number,
                        full_name: full_name.to_string(),
                        attendee_code: code.clone(),
                        email,
                        phone: input.phone.clone(),
                        organisation: input.organisation.clone(),
                        department: input.department.clone(),
                        status,
                        is_duplicate: true,
                        duplicate_type: Some("existing_db".to_string()),
                    });
                    continue;
                }
            }

            valid_records.push(ValidatedRecord {
                row_number,
                full_name: full_name.to_string(),
                attendee_code: attendee_code.unwrap_or_default(),
                email,
                phone: input.phone.clone(),
                organisation: input.organisation.clone(),
                department: input.department.clone(),
                status,
                is_duplicate: false,
                duplicate_type: None,
            });
        }

        Ok(CsvImportPreview {
            total_records: total,
            valid_records,
            invalid_records,
            duplicate_records,
        })
    }

    /// Confirm and execute a CSV import within a SQLite transaction.
    /// `duplicate_handling` is either "skip" (default) or "update".
    /// `update_ids` contains attendee codes that the user explicitly selected to update.
    pub fn confirm_csv_import(
        &mut self,
        file_path: &str,
        duplicate_handling: &str,
        update_ids: &[String],
    ) -> Result<ImportSummary, String> {
        self.confirm_csv_import_in_section(file_path, duplicate_handling, update_ids, None)
    }

    pub fn confirm_csv_import_in_section(&mut self, file_path: &str, duplicate_handling: &str, update_ids: &[String], section: Option<&str>) -> Result<ImportSummary, String> {
        let fields = section.map(|id| sections::registration_fields(&self.conn, id)).transpose().map_err(|err| err.to_string())?.flatten();
        let path = Path::new(file_path);
        let file = File::open(path).map_err(|e| format!("Failed to open file: {}", e))?;
        let mut content = String::new();
        std::io::Read::read_to_string(&mut BufReader::new(file), &mut content)
            .map_err(|e| format!("Failed to read file: {}", e))?;
        let content = Self::strip_bom(&content);

        let mut csv_reader = csv::ReaderBuilder::new()
            .flexible(true)
            .from_reader(content.as_bytes());

        let headers = csv_reader.headers().map_err(|e| format!("CSV header error: {}", e))?;
        let header_map = Self::build_header_map(&headers);

        if !header_map.contains_key("full name") {
            return Err("Missing required column: Full Name".to_string());
        }

        // ---- Pass 1: parse and validate all records (no DB writes) ----
        // Collect actions to perform inside the transaction.
        enum ImportAction {
            Insert {
                id: String,
                attendee_code: Option<String>,
                full_name: String,
                email: String,
                phone: Option<String>,
                organisation: Option<String>,
                department: Option<String>,
                status: String,
                registration_date: String,
            },
            Update {
                id: String,
                attendee_code: String,
                full_name: String,
                email: String,
                phone: Option<String>,
                organisation: Option<String>,
                department: Option<String>,
                status: String,
            },
            Skip { row_number: usize, reason: String },
            Error { row_number: usize, reason: String },
        }

        let mut actions: Vec<ImportAction> = Vec::new();
        let mut seen_codes: HashSet<String> = HashSet::new();
        let mut summary = ImportSummary {
            imported: 0,
            updated: 0,
            skipped: 0,
            errors: 0,
            details: Vec::new(),
        };

        for (row_index, result) in csv_reader.records().enumerate() {
            let row = result.map_err(|e| format!("CSV parse error at row {}: {}", row_index + 2, e))?;
            let row_number = row_index + 2;

            let mut input = Self::map_row_to_input(&row, &header_map);
            if let Some(fields) = &fields {
                if let Err(reason) = input.apply_registration_fields(fields) {
                    actions.push(ImportAction::Error { row_number, reason });
                    continue;
                }
            }

            let full_name = input.full_name.as_deref().unwrap_or("").trim();
            if full_name.is_empty() {
                actions.push(ImportAction::Error {
                    row_number,
                    reason: "Full Name is required".to_string(),
                });
                continue;
            }

            let email = input.email.as_deref().unwrap_or("").trim().to_string();
            let status = input.status.as_deref().unwrap_or("Active").trim();
            let status = match status {
                "Active" | "Inactive" => status.to_string(),
                _ => "Active".to_string(),
            };

            let attendee_code_input = input.attendee_id.as_deref().unwrap_or("").trim();
            let attendee_code = if attendee_code_input.is_empty() {
                None
            } else {
                Some(attendee_code_input.to_string())
            };

            // Check duplicate within file
            if let Some(code) = &attendee_code {
                if seen_codes.contains(code) {
                    actions.push(ImportAction::Skip {
                        row_number,
                        reason: format!("Duplicate attendee code '{}' within file (skipped)", code),
                    });
                    continue;
                }
                seen_codes.insert(code.clone());
            }

            // Check against existing database
            if let Some(code) = &attendee_code {
                let exists = self.attendee_code_exists(code, None).map_err(|e| e.to_string())?;
                if exists {
                    if duplicate_handling == "update" && update_ids.contains(code) {
                        actions.push(ImportAction::Update {
                            id: self
                                .get_attendee_by_code(code)
                                .map_err(|e| e.to_string())?
                                .ok_or_else(|| format!("Could not find existing attendee '{}' for update", code))?
                                .id
                                .clone(),
                            attendee_code: code.clone(),
                            full_name: full_name.to_string(),
                            email,
                            phone: input.phone.clone(),
                            organisation: input.organisation.clone(),
                            department: input.department.clone(),
                            status,
                        });
                        continue;
                    } else {
                        actions.push(ImportAction::Skip {
                            row_number,
                            reason: format!("Duplicate attendee code '{}' (skipped)", code),
                        });
                        continue;
                    }
                }
            }

            actions.push(ImportAction::Insert {
                id: new_id(),
                attendee_code,
                full_name: full_name.to_string(),
                email,
                phone: input.phone.clone(),
                organisation: input.organisation.clone(),
                department: input.department.clone(),
                status,
                registration_date: chrono::Utc::now().format("%Y-%m-%d").to_string(),
            });
        }

        // Allocate missing codes while holding the write lock and reserve all explicit CSV codes.
        let tx = self.conn.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        if let Some(id) = section {
            if sections::registration_fields(&tx, id).map_err(|err| err.to_string())? != fields {
                return Err("The section registration fields changed. Preview the CSV again.".into());
            }
        }
        let collects = |field| fields.as_ref().is_none_or(|configured| configured.contains(&field));
        let mut next_code = Self::next_attendee_number(&tx).map_err(|e| e.to_string())?;

        for action in actions {
            match action {
                ImportAction::Insert {
                    id,
                    attendee_code,
                    full_name,
                    email,
                    phone,
                    organisation,
                    department,
                    status,
                    registration_date,
                } => {
                    let attendee_code = attendee_code.unwrap_or_else(|| loop {
                        let candidate = format!("ATT-{next_code:04}");
                        next_code += 1;
                        if !seen_codes.contains(&candidate) {
                            break candidate;
                        }
                    });
                    let now = chrono::Utc::now().to_rfc3339();
                    tx.execute(
                        "INSERT INTO attendees (
                            id, attendee_code, full_name, email, phone, organisation,
                            department, status, registration_date, created_at, updated_at
                        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                        rusqlite::params![
                            id,
                            attendee_code,
                            full_name,
                            email,
                            phone,
                            organisation,
                            department,
                            status,
                            registration_date,
                            now.clone(),
                            now
                        ],
                    )
                    .map_err(|e| format!("Database insert error: {}", e))?;
                    if let Some(section) = section {
                        tx.execute("INSERT INTO section_attendees VALUES (?1, ?2)", rusqlite::params![section, id]).map_err(|err| err.to_string())?;
                    }
                    summary.imported += 1;
                    summary.details.push(format!("Imported attendee '{}'", full_name));
                }
                ImportAction::Update {
                    id,
                    attendee_code,
                    full_name,
                    email,
                    phone,
                    organisation,
                    department,
                    status,
                } => {
                    if let Some(section) = section {
                        let belongs: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM section_attendees WHERE section_id = ?1 AND attendee_id = ?2)", rusqlite::params![section, id], |r| r.get(0)).map_err(|err| err.to_string())?;
                        if !belongs {
                            summary.skipped += 1;
                            summary.details.push(format!("Attendee ID {attendee_code} belongs to another roster."));
                            continue;
                        }
                    }
                    let now = chrono::Utc::now().to_rfc3339();
                    tx.execute(
                        "UPDATE attendees SET
                            full_name = ?1, email = CASE WHEN ?9 THEN ?2 ELSE email END,
                            phone = CASE WHEN ?10 THEN ?3 ELSE phone END,
                            organisation = CASE WHEN ?11 THEN ?4 ELSE organisation END,
                            department = CASE WHEN ?12 THEN ?5 ELSE department END,
                            status = ?6, updated_at = ?7
                        WHERE id = ?8",
                        rusqlite::params![
                            full_name,
                            email,
                            phone,
                            organisation,
                            department,
                            status,
                            now,
                            id,
                            collects(RegistrationField::Email),
                            collects(RegistrationField::Phone),
                            collects(RegistrationField::Organisation),
                            collects(RegistrationField::Department)
                        ],
                    )
                    .map_err(|e| format!("Database update error: {}", e))?;
                    summary.updated += 1;
                    summary.details.push(format!("Updated attendee '{}'", attendee_code));
                }
                ImportAction::Skip { row_number, reason } => {
                    summary.skipped += 1;
                    summary.details.push(format!("Row {}: {}", row_number, reason));
                }
                ImportAction::Error { row_number, reason } => {
                    summary.errors += 1;
                    summary.details.push(format!("Row {}: {}", row_number, reason));
                }
            }
        }

        tx.commit().map_err(|e| format!("Transaction commit failed: {}", e))?;
        Ok(summary)
    }

    /// Get an attendee by attendee_code.
    fn get_attendee_by_code(&mut self, code: &str) -> Result<Option<Attendee>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, attendee_code, full_name, email, phone, organisation,
             department, status, registration_date, created_at, updated_at
             FROM attendees WHERE attendee_code = ?1",
        )?;

        let result = stmt.query_row([code], |row| {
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
        });

        match result {
            Ok(attendee) => Ok(Some(attendee)),
            Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Export attendees to CSV format. Returns the CSV string.
    pub fn export_attendees_csv(&mut self, attendee_ids: Option<&[String]>) -> Result<String, String> {
        let mut attendees: Vec<Attendee> = if let Some(ids) = attendee_ids {
            let mut result = Vec::new();
            for id in ids {
                if let Some(a) = self.get_attendee(id).map_err(|e| e.to_string())? {
                    result.push(a);
                }
            }
            result
        } else {
            self.list_attendees().map_err(|e| e.to_string())?
        };

        attendees.sort_by(|a, b| a.attendee_code.cmp(&b.attendee_code));

        let mut csv_output = String::new();
        csv_output.push_str("Full Name,Attendee ID,Email,Phone,Organisation,Department,Status\n");

        for attendee in &attendees {
            csv_output.push_str(&format!(
                "{},{},{},{},{},{},{}\n",
                csv_escape(&attendee.full_name),
                csv_escape(&attendee.attendee_code),
                csv_escape(&attendee.email),
                csv_escape(attendee.phone.as_deref().unwrap_or("")),
                csv_escape(attendee.organisation.as_deref().unwrap_or("")),
                csv_escape(attendee.department.as_deref().unwrap_or("")),
                csv_escape(&attendee.status),
            ));
        }

        Ok(csv_output)
    }
}

/// Escape a value for CSV output.
/// Wraps in quotes if it contains commas, quotes, or newlines.
/// Doubles any internal quotes.
/// Prefixes with a tab character to prevent spreadsheet formula injection.
fn csv_escape(value: &str) -> String {
    let needs_quotes = value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r');
    let escaped = value.replace('"', "\"\"");

    if needs_quotes {
        let starts_with_formula = escaped.starts_with('=') || escaped.starts_with('+')
            || escaped.starts_with('-') || escaped.starts_with('@');
        let prefix = if starts_with_formula { "\t" } else { "" };
        format!("{}\"{}\"", prefix, escaped)
    } else {
        let starts_with_formula = escaped.starts_with('=') || escaped.starts_with('+')
            || escaped.starts_with('-') || escaped.starts_with('@');
        if starts_with_formula {
            format!("\t{}", escaped)
        } else {
            escaped
        }
    }
}
