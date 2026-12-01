/**
 * Mock data for development previews only.
 *
 * This data is NOT persisted and does not represent actual application state.
 * It is used solely to preview the dashboard UI during development.
 * Remove or replace this file when integrating with the data layer.
 */

export interface MockAttendee {
  id: number;
  name: string;
  email: string;
  status: "Active" | "Inactive";
}

export interface MockSession {
  id: number;
  name: string;
  date: string;
  time: string;
  totalAttendees: number;
  attendedCount: number;
  status: "Scheduled" | "In Progress" | "Completed";
}

export const MOCK_ATTENDEES: MockAttendee[] = [
  { id: 1, name: "Ada Lovelace", email: "ada.lovelace@example.com", status: "Active" },
  { id: 2, name: "Grace Hopper", email: "grace.hopper@example.com", status: "Active" },
  { id: 3, name: "Alan Turing", email: "alan.turing@example.com", status: "Active" },
  { id: 4, name: "Margaret Hamilton", email: "margaret.hamilton@example.com", status: "Inactive" },
  { id: 5, name: "Katherine Johnson", email: "katherine.johnson@example.com", status: "Active" },
];

export const MOCK_SESSIONS: MockSession[] = [
  {
    id: 1,
    name: "Morning Shift",
    date: "2026-11-26",
    time: "09:00",
    totalAttendees: 24,
    attendedCount: 22,
    status: "Completed",
  },
  {
    id: 2,
    name: "Midday Shift",
    date: "2026-11-26",
    time: "11:00",
    totalAttendees: 18,
    attendedCount: 16,
    status: "Completed",
  },
  {
    id: 3,
    name: "Afternoon Shift",
    date: "2026-11-27",
    time: "14:00",
    totalAttendees: 22,
    attendedCount: 19,
    status: "Scheduled",
  },
  {
    id: 4,
    name: "Evening Shift",
    date: "2026-11-27",
    time: "10:00",
    totalAttendees: 15,
    attendedCount: 13,
    status: "Scheduled",
  },
];
