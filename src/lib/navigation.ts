import {
  HomeRegular,
  LayerRegular,
  DocumentRegular,
} from "@fluentui/react-icons";

export type NavItemId =
  | "dashboard"
  | "sections"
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
  { id: "sections", label: "Sections", Icon: LayerRegular },
  { id: "reports", label: "Reports", Icon: DocumentRegular },
];

export const VIEW_TITLES: Record<NavItemId, string> = {
  dashboard: "Dashboard",
  sections: "Sections",
  attendees: "Attendees",
  sessions: "Sessions",
  reports: "Reports",
  settings: "Settings",
};
