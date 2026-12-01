import { ReactNode } from "react";
import Sidebar from "./Sidebar";
import AppHeader from "./AppHeader";
import { type NavItemId } from "../lib/navigation";
import "./PageLayout.css";

interface PageLayoutProps {
  activeId: NavItemId;
  onSelect: (id: NavItemId) => void;
  pageTitle: string;
  children: ReactNode;
}

export default function PageLayout({
  activeId,
  onSelect,
  pageTitle,
  children,
}: PageLayoutProps) {
  return (
    <div className="page-layout">
      <Sidebar activeId={activeId} onSelect={onSelect} />
      <div className="page-body">
        <AppHeader pageTitle={pageTitle} />
        <main className="page-content">{children}</main>
      </div>
    </div>
  );
}
