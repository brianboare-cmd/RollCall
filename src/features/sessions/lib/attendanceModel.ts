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
  source: "manual" | "verified" | "legacy";
  attendeeName: string;
}

export interface DbAttendanceRecordRow {
  id: string;
  session_id: string;
  attendee_id: string;
  checked_in_at: string;
  checked_out_at: string | null;
  source: AttendanceRecord["source"];
  attendee_name: string;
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
    source: row.source,
    attendeeName: row.attendee_name,
  };
}

export function attendanceSourceLabel(source: AttendanceRecord["source"]): string {
  switch (source) {
    case "manual": return "Manual";
    case "verified": return "QR verified";
    default: return "Legacy record";
  }
}

export interface SessionAttendanceStats {
  expected: number;
  present: number;
  absent: number;
  rate: number;
}

export type DbSessionAttendanceStatsRow = [expected: number, present: number, absent: number, rate: number];

export function mapDbSessionAttendanceStatsToStats(
  [expected, present, absent, rate]: DbSessionAttendanceStatsRow,
): SessionAttendanceStats {
  return { expected, present, absent, rate };
}
