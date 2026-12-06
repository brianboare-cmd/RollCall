import type { Session } from "./sessionModel";

const dateLabel = new Intl.DateTimeFormat(undefined, {
  weekday: "short", day: "numeric", month: "short", year: "numeric", timeZone: "UTC",
});

export function formatSessionDate(date: string) {
  const day = new Date(date + "T00:00:00Z");
  return Number.isNaN(day.getTime()) ? date : dateLabel.format(day);
}

export function newestSessionsFirst(a: Session, b: Session) {
  return b.date.localeCompare(a.date) || b.startTime.localeCompare(a.startTime) || a.id.localeCompare(b.id);
}
