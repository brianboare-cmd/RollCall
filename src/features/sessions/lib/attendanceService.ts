/**
 * Thin service layer that communicates with Rust-backed Tauri commands
 * for attendance retrieval in RollCall Step 14.
 *
 * All functions invoke Tauri commands and return strongly-typed results.
 * Errors are thrown as strings so callers can display user-friendly messages.
 *
 * No private keys, enrollment tokens, cryptographic signatures, or unnecessary
 * personal information are exposed through attendance queries.
 */

import { invoke } from "@tauri-apps/api/core";
import type {
  AttendanceRecord,
  DbAttendanceRecordRow,
} from "./attendanceModel";
import { mapDbAttendanceRecordToAttendanceRecord } from "./attendanceModel";
import type {
  SessionAttendanceStats,
  DbSessionAttendanceStatsRow,
} from "./attendanceModel";
import { mapDbSessionAttendanceStatsToStats } from "./attendanceModel";
export type { AttendanceRecord, SessionAttendanceStats, NotCheckedInAttendee };
export { attendanceSourceLabel } from "./attendanceModel";

export function recordManualCheckin(sessionId: string, attendeeId: string) {
  return invoke<boolean>("record_manual_checkin", { sessionId, attendeeId });
}

interface DbNotCheckedInRow {
  id: string;
  attendee_code: string;
  full_name: string;
  email: string;
  phone: string | null;
  organisation: string | null;
  department: string | null;
  status: string;
  registration_date: string;
  created_at: string;
  updated_at: string | null;
}

interface NotCheckedInAttendee {
  id: string;
  attendeeCode: string;
  fullName: string;
  email: string;
  phone: string;
  organisation: string;
  department: string;
  status: string;
  registrationDate: string;
}

function mapDbNotCheckedInToAttendee(
  row: DbNotCheckedInRow,
): NotCheckedInAttendee {
  return {
    id: row.id,
    attendeeCode: row.attendee_code,
    fullName: row.full_name,
    email: row.email,
    phone: row.phone ?? "",
    organisation: row.organisation ?? "",
    department: row.department ?? "",
    status: row.status,
    registrationDate: row.registration_date,
  };
}

/**
 * Get all attendance records for a session, ordered by check-in time descending.
 */
export async function getSessionAttendanceRecords(
  sessionId: string,
): Promise<AttendanceRecord[]> {
  const rows: DbAttendanceRecordRow[] = await invoke(
    "get_session_attendance_records",
    { sessionId },
  );
  return rows.map(mapDbAttendanceRecordToAttendanceRecord);
}

/**
 * Get all attendance records for an attendee, ordered by check-in time descending.
 */
export async function getAttendeeAttendanceRecords(
  attendeeId: string,
): Promise<AttendanceRecord[]> {
  const rows: DbAttendanceRecordRow[] = await invoke(
    "get_attendee_attendance_records",
    { attendeeId },
  );
  return rows.map(mapDbAttendanceRecordToAttendanceRecord);
}

/**
 * Get attendance statistics for a session.
 *
 * Returns expected, present, absent, and attendance rate (percentage).
 */
export async function getSessionAttendanceStats(
  sessionId: string,
): Promise<SessionAttendanceStats> {
  const row: DbSessionAttendanceStatsRow = await invoke(
    "get_session_attendance_stats",
    { sessionId },
  );
  return mapDbSessionAttendanceStatsToStats(row);
}

/**
 * Get recent check-ins for a session, ordered by check-in time descending.
 */
export async function getSessionRecentCheckins(
  sessionId: string,
  limit: number = 10,
): Promise<AttendanceRecord[]> {
  const rows: DbAttendanceRecordRow[] = await invoke(
    "get_session_recent_checkins",
    { sessionId, limit },
  );
  return rows.map(mapDbAttendanceRecordToAttendanceRecord);
}

/**
 * Get eligible attendees who have not checked in for a session.
 */
export async function getSessionNotCheckedIn(
  sessionId: string,
): Promise<NotCheckedInAttendee[]> {
  const rows: DbNotCheckedInRow[] = await invoke(
    "get_session_not_checked_in",
    { sessionId },
  );
  return rows.map(mapDbNotCheckedInToAttendee);
}
