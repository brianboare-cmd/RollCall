/**
 * Attendance data models for RollCall Step 14.
 *
 * Mirrors the Rust AttendanceRecord domain model in
 * src-tauri/src/database/models.rs.
 */

export interface AttendanceRecord {
  id: string;
  sessionId: string;
  attendeeId: string;
  checkedInAt: string;
  checkedOutAt: string | null;
  requestId: string | null;
}

export interface DbAttendanceRecordRow {
  id: string;
  session_id: string;
  attendee_id: string;
  checked_in_at: string;
  checked_out_at: string | null;
  request_id: string | null;
}

export function mapDbAttendanceRecordToAttendanceRecord(
  row: DbAttendanceRecordRow,
): AttendanceRecord {
  return {
    id: row.id,
    sessionId: row.session_id,
    attendeeId: row.attendee_id,
    checkedInAt: row.checked_in_at,
    checkedOutAt: row.checked_out_at,
    requestId: row.request_id,
  };
}

export interface SessionAttendanceStats {
  expected: number;
  present: number;
  absent: number;
  rate: number;
}

export interface DbSessionAttendanceStatsRow {
  expected: number;
  present: number;
  absent: number;
  rate: number;
}

export function mapDbSessionAttendanceStatsToStats(
  row: DbSessionAttendanceStatsRow,
): SessionAttendanceStats {
  return {
    expected: row.expected,
    present: row.present,
    absent: row.absent,
    rate: row.rate,
  };
}
