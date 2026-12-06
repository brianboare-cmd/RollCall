import { ReactNode } from "react";
import Sidebar from "./Sidebar";
import { type NavItemId } from "../lib/navigation";
import "./PageLayout.css";

interface PageLayoutProps {
  activeId: NavItemId;
  onSelect: (id: NavItemId) => void;
  children: ReactNode;
}

export default function PageLayout({
  activeId,
  onSelect,
  children,
}: PageLayoutProps) {
  return (
    <div className="page-layout">
      <Sidebar activeId={activeId} onSelect={onSelect} />
      <div className="page-body">
        <main className="page-content">{children}</main>
      </div>
    </div>
  );
}
