import { Nav, NavItem } from "@fluentui/react-components";
import { SettingsRegular } from "@fluentui/react-icons";
import { NAV_ITEMS, VIEW_TITLES, type NavItemId } from "../lib/navigation";
import "./Sidebar.css";

interface SidebarProps {
  activeId: NavItemId;
  onSelect: (id: NavItemId) => void;
}

export default function Sidebar({ activeId, onSelect }: SidebarProps) {
  return (
    <nav className="sidebar" aria-label="Main navigation">
      <div className="nav-main">
        <Nav selectedValue={activeId} onNavItemSelect={(_ev, data) => onSelect(data.value as NavItemId)}>
          {NAV_ITEMS.map((item) => (
            <div
              key={item.id}
              className={`nav-item-wrapper${activeId === item.id ? " nav-item-wrapper--active" : ""}`}
            >
              <NavItem
                value={item.id}
                icon={<item.Icon className={`nav-icon${activeId === item.id ? " nav-icon--active" : ""}`} />}
              >
                <span className={`nav-label${activeId === item.id ? " nav-label--active" : ""}`}>
                  {item.label}
                </span>
              </NavItem>
            </div>
          ))}
        </Nav>
      </div>

      <div className="nav-spacer" />

      <div className="nav-bottom">
        <div
          className={`nav-item-wrapper settings-button${activeId === "settings" ? " nav-item-wrapper--active" : ""}`}
          onClick={() => onSelect("settings")}
          title="Settings"
          role="button"
          tabIndex={0}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.preventDefault();
              onSelect("settings");
            }
          }}
        >
          <SettingsRegular className={`nav-icon${activeId === "settings" ? " nav-icon--active" : ""}`} />
          <span className={`nav-label${activeId === "settings" ? " nav-label--active" : ""}`}>
            {VIEW_TITLES.settings}
          </span>
        </div>
      </div>
    </nav>
  );
}
