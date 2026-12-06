import type { RegistrationField } from "./registrationFields";
import { invoke } from "@tauri-apps/api/core";
import { mapDbAttendeeToAttendee, type Attendee, type DbAttendeeRow } from "../attendees/lib/attendeeModel";

export interface SectionInput {
  name: string;
  code: string;
  description: string;
  registration_fields?: RegistrationField[] | null;
}

export interface Section extends SectionInput {
  id: string;
  attendee_count: number;
  active_session_id: string | null;
  active_session_name: string | null;
  active_session_status: string | null;
  last_session_date: string | null;
}

export interface RosterEntry {
  attendee: Attendee;
  enrolled: boolean;
}

export function listSections() {
  return invoke<Section[]>("list_sections");
}

export function countSectionAttendees() {
  return invoke<number>("count_section_attendees");
}

export function saveSection(section: SectionInput, id?: string) {
  return invoke<string>("save_section", { id, section });
}

export function deleteSection(sectionId: string) {
  return invoke<void>("delete_section", { sectionId });
}

export async function listRoster(sectionId: string): Promise<RosterEntry[]> {
  const rows = await invoke<{ attendee: DbAttendeeRow; enrolled: boolean }[]>("list_section_attendees", { sectionId });
  return rows.map((row) => ({ attendee: mapDbAttendeeToAttendee(row.attendee), enrolled: row.enrolled }));
}

export function addExistingAttendee(sectionId: string, attendeeId: string) {
  return invoke<void>("add_existing_section_attendee", { sectionId, attendeeId });
}

export function removeSectionAttendee(sectionId: string, attendeeId: string) {
  return invoke<void>("remove_section_attendee", { sectionId, attendeeId });
}

export async function registerAttendee(sectionId: string, attendee: Attendee) {
  await invoke("register_section_attendee", {
    sectionId,
    attendee: {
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
    },
  });
}
