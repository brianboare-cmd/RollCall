/**
 * Session data model for RollCall.
 *
 * Mirrors the Rust Session domain model in src-tauri/src/database/models.rs.
 */
export interface Session {
  id: string;
  name: string;
  description: string;
  date: string;
  startTime: string;
  endTime: string | null;
  location: string;
  expectedAttendees: number | null;
  status: "Scheduled" | "In Progress" | "Paused" | "Completed" | "Cancelled";
  createdAt: string;
  updatedAt: string | null;
  eligibleAttendeeIds: string[];
}

export interface NewSession {
  name: string;
  description: string;
  date: string;
  startTime: string;
  endTime: string | null;
  location: string;
  expectedAttendees: number | null;
  status: "Scheduled" | "In Progress" | "Paused" | "Completed" | "Cancelled";
  eligibleAttendeeIds: string[];
}

export interface SessionStatusTransition {
  from: Session["status"];
  to: Session["status"];
  label: string;
}

export const VALID_SESSION_TRANSITIONS: SessionStatusTransition[] = [
  { from: "Scheduled", to: "In Progress", label: "Start" },
  { from: "Scheduled", to: "Cancelled", label: "Cancel" },
  { from: "In Progress", to: "Paused", label: "Pause" },
  { from: "In Progress", to: "Completed", label: "Complete" },
  { from: "Paused", to: "In Progress", label: "Resume" },
  { from: "Paused", to: "Completed", label: "Complete" },
  { from: "Paused", to: "Cancelled", label: "Cancel" },
];

export const SESSION_STATUS_LABELS: Record<Session["status"], string> = {
  Scheduled: "Scheduled",
  "In Progress": "In Progress",
  Paused: "Paused",
  Completed: "Completed",
  Cancelled: "Cancelled",
};

export interface DbSessionRow {
  id: string;
  name: string;
  description: string | null;
  date: string;
  start_time: string;
  end_time: string | null;
  location: string | null;
  expected_attendees?: number | null;
  status: string;
  created_at: string;
  updated_at: string | null;
}

export function mapDbSessionToSession(row: DbSessionRow): Session {
  return {
    id: row.id,
    name: row.name,
    description: row.description ?? "",
    date: row.date,
    startTime: row.start_time,
    endTime: row.end_time ?? null,
    location: row.location ?? "",
    expectedAttendees: row.expected_attendees ?? null,
    status: row.status as "Scheduled" | "In Progress" | "Paused" | "Completed" | "Cancelled",
    createdAt: row.created_at,
    updatedAt: row.updated_at ?? null,
    eligibleAttendeeIds: [],
  };
}

export interface EligibleAttendee {
  id: string;
  attendeeCode: string;
  fullName: string;
  email: string;
  isSelected: boolean;
}
