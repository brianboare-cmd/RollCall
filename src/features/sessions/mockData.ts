/**
 * Mock data for development previews only.
 *
 * This data is NOT persisted and does not represent actual application state.
 * It is used solely to preview the sessions UI during development.
 * Session IDs are unique within this dataset.
 * Remove or replace this file when integrating with the data layer.
 */

export interface Session {
  id: string;
  name: string;
  description: string;
  date: string;
  startTime: string;
  endTime: string | null;
  eligibleAttendeeIds: string[];
  location: string;
  status: "Scheduled" | "In Progress" | "Paused" | "Completed" | "Cancelled";
  createdAt: string;
  updatedAt: string | null;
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

export const MOCK_ATTENDEES_SESSIONS: Session[] = [
  {
    id: "SESS-1001",
    name: "Morning Shift",
    description: "Morning attendance session for all staff",
    date: "2026-11-26",
    startTime: "09:00",
    endTime: null,
    eligibleAttendeeIds: ["ATT-1001", "ATT-1002", "ATT-1003", "ATT-1004", "ATT-1005"],
    location: "Main Hall",
    status: "Scheduled",
    createdAt: "2026-11-20T09:00:00Z",
    updatedAt: null,
  },
  {
    id: "SESS-1002",
    name: "Midday Shift",
    description: "Midday attendance session for all staff",
    date: "2026-11-26",
    startTime: "12:00",
    endTime: null,
    eligibleAttendeeIds: ["ATT-1001", "ATT-1003", "ATT-1005", "ATT-1007"],
    location: "Conference Room A",
    status: "Scheduled",
    createdAt: "2026-11-20T09:00:00Z",
    updatedAt: null,
  },
  {
    id: "SESS-1003",
    name: "Afternoon Shift",
    description: "Afternoon attendance session for all staff",
    date: "2026-11-27",
    startTime: "14:00",
    endTime: null,
    eligibleAttendeeIds: ["ATT-1002", "ATT-1004", "ATT-1006", "ATT-1008", "ATT-1010"],
    location: "Main Hall",
    status: "Scheduled",
    createdAt: "2026-11-20T09:00:00Z",
    updatedAt: null,
  },
  {
    id: "SESS-1004",
    name: "Evening Shift",
    description: "Evening attendance session for all staff",
    date: "2026-11-27",
    startTime: "18:00",
    endTime: null,
    eligibleAttendeeIds: ["ATT-1003", "ATT-1005", "ATT-1007", "ATT-1009", "ATT-1011"],
    location: "Conference Room B",
    status: "Scheduled",
    createdAt: "2026-11-20T09:00:00Z",
    updatedAt: null,
  },
];
