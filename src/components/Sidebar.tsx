import { SettingsRegular } from "@fluentui/react-icons";
import { NAV_ITEMS, type NavItemId } from "../lib/navigation";
import "./Sidebar.css";

interface SidebarProps {
  activeId: NavItemId;
  collapsed?: boolean;
  onSelect: (id: NavItemId) => void;
}

export default function Sidebar({ activeId, collapsed = false, onSelect }: SidebarProps) {
  return (
    <nav id="rollcall-sidebar" className="sidebar" data-collapsed={collapsed} aria-label="Main navigation">
      {!collapsed && <div className="desktop-nav-brand">RollCall</div>}
      {NAV_ITEMS.map(({ id, label, Icon }) => (
        <button key={id} type="button" className="desktop-nav-button" aria-label={label} title={collapsed ? label : undefined} aria-current={id === activeId ? "page" : undefined} onClick={() => onSelect(id)}>
          <Icon aria-hidden="true" />{!collapsed && <span>{label}</span>}
        </button>
      ))}
      <div className="desktop-nav-settings">
        <button type="button" className="desktop-nav-button" aria-label="Settings" title={collapsed ? "Settings" : undefined} aria-current={activeId === "settings" ? "page" : undefined} onClick={() => onSelect("settings")}>
          <SettingsRegular aria-hidden="true" />{!collapsed && <span>Settings</span>}
        </button>
      </div>
    </nav>
  );
}
