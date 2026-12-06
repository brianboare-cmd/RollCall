/**
 * Thin service layer that communicates with Rust-backed Tauri commands
 * for session CRUD operations and session management.
 *
 * All functions invoke Tauri commands and return strongly-typed results.
 * Errors are thrown as strings so callers can display user-friendly messages.
 */

import { invoke } from "@tauri-apps/api/core";
import {
  Session,
  NewSession,
  DbSessionRow,
  mapDbSessionToSession,
} from "./sessionModel";

export interface SessionLocation {
  latitude: number;
  longitude: number;
  radius_meters: number;
}

export interface SessionSetup {
  location: SessionLocation | null;
  attendee_ids: string[] | null;
}

export function getSessionEligibilitySelection(sessionId: string) {
  return invoke<string[] | null>("get_session_eligibility_selection", { sessionId });
}

export function startSectionSession(sessionId: string) {
  return invoke<void>("start_section_session", { sessionId });
}

/**
 * List all sessions, ordered by date descending.
 */
export async function listSessions(sectionId?: string): Promise<Session[]> {
  const rows: DbSessionRow[] = await invoke("list_sessions", { sectionId });
  return rows.map(mapDbSessionToSession);
}

export async function listSectionSessions<T extends { id: string; name: string }>(sections: T[]) {
  const groups = await Promise.all(sections.map(async (section) =>
    (await listSessions(section.id)).map((session) => ({ section, session }))
  ));
  return groups.flat();
}

/**
 * Get a single session by ID.
 */
export async function getSession(id: string): Promise<Session | null> {
  const row: DbSessionRow | null = await invoke("get_session", { id });
  if (!row) return null;
  return mapDbSessionToSession(row);
}

/**
 * Create a new session.
 */
export async function createSession(session: NewSession, sectionId?: string, setup?: SessionSetup): Promise<Session> {
  const row: DbSessionRow = await invoke("create_session", { session: dbSession(session), sectionId, setup });
  return mapDbSessionToSession(row);
}

/**
 * Update an existing session.
 */
export async function updateSession(session: Session, setup?: SessionSetup): Promise<Session> {
  const row: DbSessionRow = await invoke("update_session", { session: dbSession(session), setup });
  return mapDbSessionToSession(row);
}

/**
 * Delete a session.
 * Throws if the session has attendance records.
 */
export async function deleteSession(id: string): Promise<void> {
  await invoke("delete_session", { id });
}

/**
 * Change session status.
 * Supported transitions:
 *   Scheduled -> In Progress, Cancelled
 *   In Progress -> Paused, Completed
 *   Paused -> In Progress, Completed, Cancelled
 *   Completed / Cancelled -> no transitions allowed
 */
export async function changeSessionStatus(
  id: string,
  newStatus: "Scheduled" | "In Progress" | "Paused" | "Completed" | "Cancelled"
): Promise<Session> {
  const row: DbSessionRow = await invoke("change_session_status", { id, newStatus });
  return mapDbSessionToSession(row);
}

/**
 * Get eligible attendees for a session.
 */
export async function getSessionAttendees(sessionId: string): Promise<AttendeeWithSelection[]> {
  const rows: DbSessionAttendeeRow[] = await invoke("get_session_attendees", { sessionId });
  return rows.map(mapDbSessionAttendeeToEligibleAttendee);
}

/**
 * Set eligibility roster for a session.
 */
export async function setSessionAttendees(
  sessionId: string,
  attendeeIds: string[]
): Promise<void> {
  await invoke("set_session_attendees", { sessionId, attendeeIds });
}

interface DbSessionAttendeeRow {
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

interface AttendeeWithSelection {
  id: string;
  attendeeCode: string;
  fullName: string;
  email: string;
  phone: string;
  organisation: string;
  department: string;
  status: string;
  registrationDate: string;
  isSelected: boolean;
}

function mapDbSessionAttendeeToEligibleAttendee(row: DbSessionAttendeeRow): AttendeeWithSelection {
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
    isSelected: true, // All attendees in the eligibility list are selected
  };
}

function dbSession(session: NewSession | Session) {
  return {
    id: "id" in session ? session.id : "",
    name: session.name,
    description: session.description || null,
    date: session.date,
    start_time: session.startTime,
    end_time: session.endTime,
    location: session.location || null,
    expected_attendees: session.expectedAttendees,
    status: session.status,
    created_at: "createdAt" in session ? session.createdAt : "",
    updated_at: "updatedAt" in session ? session.updatedAt : null,
  };
}
