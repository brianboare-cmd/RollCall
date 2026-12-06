/**
 * Thin service layer that communicates with Rust-backed Tauri commands
 * for attendee CRUD operations and CSV import/export.
 *
 * All functions invoke Tauri commands and return strongly-typed results.
 * Errors are thrown as strings so callers can display user-friendly messages.
 */

import { invoke } from "@tauri-apps/api/core";
import {
  Attendee,
  NewAttendee,
  mapDbAttendeeToAttendee,
  DbAttendeeRow,
} from "./attendeeModel";

/**
 * List all attendees from the database, ordered by attendee code.
 */
export async function listAttendees(): Promise<Attendee[]> {
  const rows: DbAttendeeRow[] = await invoke("list_attendees");
  return rows.map(mapDbAttendeeToAttendee);
}

/**
 * Get a single attendee by ID.
 */
export async function getAttendee(id: string): Promise<Attendee | null> {
  const row: DbAttendeeRow | null = await invoke("get_attendee", { id });
  if (!row) return null;
  return mapDbAttendeeToAttendee(row);
}

/**
 * Create a new attendee.
 */
export async function createAttendee(attendee: NewAttendee): Promise<Attendee> {
  const row: DbAttendeeRow = await invoke("create_attendee", { attendee });
  return mapDbAttendeeToAttendee(row);
}

/**
 * Update an existing attendee.
 */
export async function updateAttendee(attendee: Attendee): Promise<Attendee> {
  const row: DbAttendeeRow = await invoke("update_attendee", { attendee: {
    id: attendee.id,
    attendee_code: attendee.attendeeCode,
    full_name: attendee.fullName,
    email: attendee.email,
    phone: attendee.phone || null,
    organisation: attendee.organisation || null,
    department: attendee.department || null,
    status: attendee.status,
    registration_date: attendee.registrationDate,
    created_at: attendee.createdAt,
    updated_at: attendee.updatedAt,
  } });
  return mapDbAttendeeToAttendee(row);
}

/**
 * Delete an attendee by ID.
 * Throws if the attendee has attendance records.
 */
export async function deleteAttendee(id: string): Promise<void> {
  await invoke("delete_attendee", { id });
}

// ============================================================================
// CSV Import/Export Service
// ============================================================================

export interface CsvImportPreview {
  total_records: number;
  valid_records: CsvValidatedRecord[];
  invalid_records: CsvInvalidRecord[];
  duplicate_records: CsvValidatedRecord[];
}

export interface CsvValidatedRecord {
  row_number: number;
  full_name: string;
  attendee_code: string;
  email: string;
  phone: string | null;
  organisation: string | null;
  department: string | null;
  status: string;
  is_duplicate: boolean;
  duplicate_type: string | null;
}

export interface CsvInvalidRecord {
  row_number: number;
  errors: string[];
  raw_data: CsvRawInput;
}

export interface CsvRawInput {
  full_name: string | null;
  attendee_id: string | null;
  email: string | null;
  phone: string | null;
  organisation: string | null;
  department: string | null;
  status: string | null;
}

export interface ImportSummary {
  imported: number;
  updated: number;
  skipped: number;
  errors: number;
  details: string[];
}

/**
 * Preview a CSV import without modifying the database.
 * Opens a file selection dialog, parses the CSV, and returns validation results.
 */
export async function previewCsvImport(filePath: string, sectionId?: string): Promise<CsvImportPreview> {
  return invoke("preview_csv_import", { filePath, sectionId });
}

/**
 * Confirm and execute a CSV import within a SQLite transaction.
 * `duplicateHandling` is either "skip" (default) or "update".
 * `updateIds` contains attendee codes explicitly selected for updating.
 */
export async function confirmCsvImport(
  filePath: string,
  duplicateHandling: string,
  updateIds: string[],
  sectionId?: string,
): Promise<ImportSummary> {
  return invoke("confirm_csv_import", {
    filePath,
    duplicateHandling,
    updateIds,
    sectionId,
  });
}

/**
 * Export attendees to CSV format.
 * If `attendeeIds` is provided, only those attendees are exported.
 * Otherwise, all attendees are exported.
 */
export async function exportAttendeesCsv(
  attendeeIds?: string[]
): Promise<string> {
  return invoke("export_attendees_csv", { attendeeIds });
}

/**
 * Download a blank CSV template with supported column headers.
 */
export async function downloadCsvTemplate(): Promise<string> {
  return invoke("download_csv_template");
}

// ============================================================================
// Device Management Service
// ============================================================================

export interface EnrollmentTokenResponse {
  token: string;
  attendee_id: string;
  expires_at: string;
  ttl_seconds: number;
  qr_content: string;
}

export interface DeviceRegistrationResponse {
  device_id: string;
  attendee_id: string;
  registered_at: string;
  workstation_public_keys: {
    workstation_id: string;
    ed25519_public_key: string;
    x25519_public_key: string;
    created_at: string;
    identity_version: number;
  };
}

export interface AttendeeDevice {
  device_id: string;
  attendee_id: string;
  workstation_id: string;
  device_public_key: string;
  device_name: string | null;
  registered_at: string;
  last_seen_at: string | null;
  is_active: boolean;
  revoked_at: string | null;
  revocation_reason: string | null;
}

export interface DeviceRegistrationRequest {
  enrollment_token: string;
  device_public_key: string;
  device_name: string | null;
  proof_signature: string;
  proof_message: string;
}

/**
 * Generate a one-time enrollment token for an attendee.
 * Returns a token that can be used by the mobile app to register a device.
 */
export async function generateEnrollmentToken(
  attendeeId: string
): Promise<EnrollmentTokenResponse> {
  return invoke("generate_enrollment_token_cmd", { attendeeId });
}

/**
 * List registered devices for an attendee on this workstation.
 */
export async function listAttendeeDevices(
  attendeeId: string
): Promise<AttendeeDevice[]> {
  return invoke("list_attendee_devices_cmd", { attendee_id: attendeeId });
}

/**
 * Revoke a registered device.
 */
export async function revokeDevice(
  deviceId: string,
  reason?: string
): Promise<void> {
  return invoke("revoke_device_cmd", { deviceId, reason });
}

/**
 * Replace an active device with a new one.
 */
export async function replaceDevice(
  oldDeviceId: string,
  request: DeviceRegistrationRequest
): Promise<DeviceRegistrationResponse> {
  return invoke("replace_device_cmd", {
    oldDeviceId,
    request,
  });
}
