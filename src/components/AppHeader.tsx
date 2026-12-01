import { HomeRegular } from "@fluentui/react-icons";
import "./AppHeader.css";

interface AppHeaderProps {
  pageTitle: string;
}

export default function AppHeader({ pageTitle }: AppHeaderProps) {
  return (
    <header className="app-header">
      <div className="app-header-brand">
        <HomeRegular className="brand-icon" />
        <span className="brand-name">RollCall</span>
      </div>
      <span className="page-title">{pageTitle}</span>
    </header>
  );
}
