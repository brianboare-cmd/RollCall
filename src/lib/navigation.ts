import {
  HomeRegular,
  PeopleRegular,
  CalendarClockRegular,
  DocumentRegular,
} from "@fluentui/react-icons";

export type NavItemId =
  | "dashboard"
  | "attendees"
  | "sessions"
  | "reports"
  | "settings";

export interface NavItemConfig {
  id: NavItemId;
  label: string;
  Icon: React.ElementType;
}

export const NAV_ITEMS: NavItemConfig[] = [
  { id: "dashboard", label: "Dashboard", Icon: HomeRegular },
  { id: "attendees", label: "Attendees", Icon: PeopleRegular },
  { id: "sessions", label: "Sessions", Icon: CalendarClockRegular },
  { id: "reports", label: "Reports", Icon: DocumentRegular },
];

export const VIEW_TITLES: Record<NavItemId, string> = {
  dashboard: "Dashboard",
  attendees: "Attendees",
  sessions: "Sessions",
  reports: "Reports",
  settings: "Settings",
};
