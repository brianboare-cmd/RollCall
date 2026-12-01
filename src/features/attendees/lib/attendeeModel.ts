/**
 * Attendee data model for RollCall.
 *
 * The `id` field is an internal UUID used for database operations.
 * The `attendeeCode` field is the human-readable code (e.g., "ATT-1001")
 * displayed to users.
 */
export interface Attendee {
  id: string;
  attendeeCode: string;
  fullName: string;
  email: string;
  phone: string;
  organisation: string;
  department: string;
  status: "Active" | "Inactive";
  registrationDate: string;
  createdAt: string;
  updatedAt: string | null;
}

export interface NewAttendee {
  fullName: string;
  attendeeCode: string;
  email: string;
  phone: string;
  organisation: string;
  department: string;
  status: "Active" | "Inactive";
  registrationDate: string;
}

export interface DbAttendeeRow {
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

export function mapDbAttendeeToAttendee(row: DbAttendeeRow): Attendee {
  return {
    id: row.id,
    attendeeCode: row.attendee_code,
    fullName: row.full_name,
    email: row.email,
    phone: row.phone ?? "",
    organisation: row.organisation ?? "",
    department: row.department ?? "",
    status: row.status as "Active" | "Inactive",
    registrationDate: row.registration_date,
    createdAt: row.created_at,
    updatedAt: row.updated_at ?? null,
  };
}
