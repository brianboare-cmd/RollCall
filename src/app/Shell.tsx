import { useEffect, useState, type ReactNode } from "react";
import { Button, Spinner } from "@fluentui/react-components";
import { ArrowRightRegular } from "@fluentui/react-icons";
import Sidebar from "../components/Sidebar";
import WindowTitleBar from "../components/WindowTitleBar";
import DashboardView from "../features/dashboard/DashboardView";
import SectionReportsOverview from "../features/sections/SectionReportsOverview";
import SettingsView from "../features/settings/SettingsView";
import type { AppearanceProps } from "../features/settings/AppearanceSettings";
import SectionForm from "../features/sections/SectionForm";
import SectionDirectory from "../features/sections/SectionDirectory";
import SectionWorkspace, { type SectionEntry } from "../features/sections/SectionWorkspace";
import SessionsView from "../features/sessions/SessionsView";
import { listSections, type Section } from "../features/sections/sectionService";
import type { NavItemId } from "../lib/navigation";
import rollCallMark from "../assets/rollcall-mark.png";
import "./Shell.css";

export default function Shell(appearanceProps: AppearanceProps) {
  const [sections, setSections] = useState<Section[] | null>(null);
  const [activeNav, setActiveNav] = useState<NavItemId>("dashboard");
  const [openSectionId, setOpenSectionId] = useState<string | null>(null);
  const [entryTab, setEntryTab] = useState<SectionEntry>("sessions");
  const [liveId, setLiveId] = useState<string>();
  const [form, setForm] = useState<"new" | Section | null>(null);
  const [setup, setSetup] = useState<"welcome" | "section" | null>(null);
  const [error, setError] = useState("");
  const [sidebarOpen, setSidebarOpen] = useState(true);

  async function refresh() {
    try {
      const data = await listSections();
      setSections(data);
      setError("");
      return data;
    } catch (reason) {
      setError(String(reason));
      return null;
    }
  }

  useEffect(() => {
    let active = true;
    listSections().then((data) => {
      if (!active) return;
      setSections(data);
      if (data.length === 0) setSetup("welcome");
    }).catch((reason) => {
      if (active) setError(String(reason));
    });
    return () => { active = false; };
  }, []);

  function openSection(id: string, sessionId?: string, tab: SectionEntry = "sessions") {
    setActiveNav("sections");
    setOpenSectionId(id);
    setLiveId(sessionId);
    setEntryTab(sessionId ? "sessions" : tab);
    setForm(null);
  }

  async function completeForm(id: string) {
    const data = await refresh();
    if (!data) return;
    setSetup(null);
    openSection(id, undefined, setup === "section" ? "first-session" : "attendees");
  }

  function selectNav(id: NavItemId) {
    setActiveNav(id);
    setOpenSectionId(null);
    setForm(null);
    setLiveId(undefined);
    void refresh();
  }

  function windowFrame(content: ReactNode, showSidebar = false) {
    return (
      <div className="rollcall-window">
        <WindowTitleBar sidebarOpen={sidebarOpen} onToggleSidebar={showSidebar ? () => setSidebarOpen((open) => !open) : undefined} />
        <div className="rollcall-window-content">{content}</div>
      </div>
    );
  }

  if (sections === null) {
    return windowFrame(<main className="desktop-loading">{error ? <><p role="alert">{error}</p><Button onClick={async () => { if ((await refresh())?.length === 0) setSetup("welcome"); }}>Try again</Button></> : <Spinner label="Opening RollCall" />}</main>);
  }

  if (setup === "welcome") {
    return windowFrame(
      <main className="rollcall-welcome">
        <div className="rollcall-welcome-copy">
          <h1>Welcome to RollCall</h1>
          <p>Create a section, then add and start your first attendance session.</p>
          <Button appearance="primary" icon={<ArrowRightRegular />} iconPosition="after" onClick={() => setSetup("section")}>Get started</Button>
        </div>
        <div className="rollcall-welcome-art" aria-hidden="true">
          <img src={rollCallMark} alt="" />
        </div>
      </main>
    );
  }

  if (setup === "section") {
    return windowFrame(<main>{error && <p role="alert">{error}</p>}<SectionForm first onBack={() => setSetup("welcome")} onSaved={completeForm} /></main>);
  }

  const openSectionRecord = sections.find((section) => section.id === openSectionId);

  return windowFrame(
    <div className="rollcall-shell">
      <Sidebar activeId={activeNav} collapsed={!sidebarOpen} onSelect={selectNav} />
      <main className="rollcall-main">
        {error && <p role="alert">{error}</p>}
        {form ? <SectionForm key={form === "new" ? "new" : form.id} section={form === "new" ? undefined : form}
          onBack={() => setForm(null)} onSaved={completeForm} />
          : openSectionRecord ? <SectionWorkspace key={openSectionRecord.id} section={openSectionRecord} liveId={liveId} entryTab={entryTab}
              onBack={() => selectNav("sections")} onRosterChange={() => void refresh()} />
          : activeNav === "reports" ? <SectionReportsOverview sections={sections} />
          : activeNav === "sessions" ? <SessionsView sections={sections} onBack={() => selectNav("dashboard")} />
          : activeNav === "settings" ? <SettingsView {...appearanceProps} />
          : activeNav === "dashboard" ? <DashboardView sections={sections} onOpen={openSection} onNew={() => setForm("new")}
              onSelectSessions={() => selectNav("sessions")} onSelectReports={() => selectNav("reports")} />
          : <SectionDirectory sections={sections} onOpen={openSection}
              onNew={() => setForm("new")} onOpenRoster={(id) => openSection(id, undefined, "attendees")} onEdit={setForm}
              onDeleted={(id) => setSections((current) => current?.filter((section) => section.id !== id) ?? null)} />}
      </main>
    </div>,
    true,
  );
}
