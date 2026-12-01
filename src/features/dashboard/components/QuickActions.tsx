import {
  CalendarClockRegular,
  PeopleRegular,
  DocumentRegular,
} from "@fluentui/react-icons";
import { useNavigation } from "../../../lib/navigationContext";

interface QuickActionItem {
  label: string;
  description: string;
  icon: React.ElementType;
  navigateTo: "sessions" | "attendees" | "reports";
}

const QUICK_ACTIONS: QuickActionItem[] = [
  {
    label: "Create New Session",
    description: "Start a new attendance session",
    icon: CalendarClockRegular,
    navigateTo: "sessions",
  },
  {
    label: "Manage Attendees",
    description: "View and edit attendee records",
    icon: PeopleRegular,
    navigateTo: "attendees",
  },
  {
    label: "View Reports",
    description: "Export attendance reports",
    icon: DocumentRegular,
    navigateTo: "reports",
  },
];

export default function QuickActions() {
  const { navigateTo } = useNavigation();

  return (
    <div className="quick-actions">
      <div className="section-header">
        <h2 className="section-title">Quick Actions</h2>
        <p className="section-subtitle">
          Common tasks to get you started.
        </p>
      </div>
      <div className="quick-actions-row">
        {QUICK_ACTIONS.map((action) => (
          <button
            key={action.label}
            type="button"
            className="quick-action-button"
            onClick={() => navigateTo(action.navigateTo)}
            aria-label={action.label}
          >
            <action.icon className="quick-action-icon" />
            <div className="quick-action-text">
              <span className="quick-action-title">{action.label}</span>
              <span className="quick-action-description">
                {action.description}
              </span>
            </div>
          </button>
        ))}
      </div>
    </div>
  );
}
