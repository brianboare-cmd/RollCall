use crate::database::connection::open_db;
use crate::database::models::Attendee;
use crate::database::models::new_id;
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

        self.conn.execute(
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

    /// Delete an attendee. Fails if the attendee has attendance records.
    pub fn delete_attendee(&mut self, id: &str) -> Result<()> {
        // Check if attendee has attendance records (foreign key RESTRICT will handle this,
        // but we give a clearer error message)
        let count: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM attendance_records WHERE attendee_id = ?1",
            [id],
            |row| row.get(0),
        )?;

        if count > 0 {
            return Err(rusqlite::Error::InvalidQuery);
        }

        self.conn.execute(
            "DELETE FROM attendees WHERE id = ?1",
            [id],
        )?;

        Ok(())
    }

    /// Generate the next attendee code (e.g., ATT-1013) based on existing codes.
    fn generate_next_attendee_code(&mut self) -> Result<String> {
        let max_code: Option<String> = self.conn.query_row(
            "SELECT attendee_code FROM attendees WHERE attendee_code IS NOT NULL ORDER BY attendee_code DESC LIMIT 1",
            [],
            |row| row.get(0)
        ).ok();

        let next_num = match max_code {
            Some(code) => {
                if let Some(num_str) = code.strip_prefix("ATT-") {
                    num_str.parse::<i32>().unwrap_or(0) + 1
                } else {
                    1001
                }
            }
            None => 1001,
        };

        Ok(format!("ATT-{:04}", next_num))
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
            phone: get("phone"),
            organisation: get("organisation"),
            department: get("department"),
            status: get("status"),
        }
    }

    /// Strip UTF-8 BOM from the beginning of a string if present.
    fn strip_bom(content: &str) -> &str {
        content.strip_prefix('\u{FEFF}').unwrap_or(content)
    }

    /// Preview a CSV import without modifying the database.
    /// Reads the file, parses and validates all records, returns a preview.
    pub fn preview_csv_import(&mut self, file_path: &str) -> Result<CsvImportPreview, String> {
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

            let input = Self::map_row_to_input(&row, &header_map);
            let mut errors = Vec::new();

            let full_name = input.full_name.as_deref().unwrap_or("").trim();
            if full_name.is_empty() {
                errors.push("Full Name is required".to_string());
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

            if !errors.is_empty() {
                invalid_records.push(InvalidRecord {
                    row_number,
                    errors,
                    raw_data: input,
                });
                continue;
            }

            let final_code = attendee_code.unwrap_or_else(|| {
                self.generate_next_attendee_code().unwrap_or_else(|_| "ATT-1001".to_string())
            });

            valid_records.push(ValidatedRecord {
                row_number,
                full_name: full_name.to_string(),
                attendee_code: final_code,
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
                attendee_code: String,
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

            let input = Self::map_row_to_input(&row, &header_map);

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

            // Generate attendee code if missing
            let final_code = attendee_code.unwrap_or_else(|| {
                self.generate_next_attendee_code().unwrap_or_else(|_| "ATT-1001".to_string())
            });

            actions.push(ImportAction::Insert {
                id: new_id(),
                attendee_code: final_code,
                full_name: full_name.to_string(),
                email,
                phone: input.phone.clone(),
                organisation: input.organisation.clone(),
                department: input.department.clone(),
                status,
                registration_date: chrono::Utc::now().format("%Y-%m-%d").to_string(),
            });
        }

        // ---- Pass 2: execute all actions inside a transaction ----
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;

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
                    let now = chrono::Utc::now().to_rfc3339();
                    tx.execute(
                        "UPDATE attendees SET
                            full_name = ?1, email = ?2, phone = ?3, organisation = ?4,
                            department = ?5, status = ?6, updated_at = ?7
                        WHERE id = ?8",
                        rusqlite::params![
                            full_name,
                            email,
                            phone,
                            organisation,
                            department,
                            status,
                            now,
                            id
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
