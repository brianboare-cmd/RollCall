import { useNavigation } from "../lib/navigationContext";
import PageLayout from "../components/PageLayout";
import { VIEW_TITLES, type NavItemId } from "../lib/navigation";
import DashboardView from "../features/dashboard/DashboardView";
import AttendeesView from "../features/attendees/AttendeesView";
import SessionsView from "../features/sessions/SessionsView";
import ReportsView from "../features/reports/ReportsView";
import SettingsView from "../features/settings/SettingsView";

function renderView(view: NavItemId) {
  switch (view) {
    case "dashboard":
      return <DashboardView />;
    case "attendees":
      return <AttendeesView />;
    case "sessions":
      return <SessionsView />;
    case "reports":
      return <ReportsView />;
    case "settings":
      return <SettingsView />;
  }
}

export default function Shell() {
  const { activeId, navigateTo } = useNavigation();

  return (
    <PageLayout
      activeId={activeId}
      onSelect={navigateTo}
      pageTitle={VIEW_TITLES[activeId]}
    >
      {renderView(activeId)}
    </PageLayout>
  );
}
