import { lazy, Suspense, useEffect, useState } from "react";
import { Button, Spinner } from "@fluentui/react-components";
import { ArrowLeftRegular } from "@fluentui/react-icons";
import { getSessionAttendanceStats } from "../sessions/lib/attendanceService";
import { listSessions } from "../sessions/lib/sessionService";
import type { Section } from "./sectionService";

const ReportsView = lazy(() => import("../reports/ReportsView"));

export default function SectionReportsOverview({ sections }: { sections: Section[] }) {
  const [rows, setRows] = useState<{ section: Section; completed: number; present: number; expected: number }[]>();
  const [error, setError] = useState("");
  const [sectionId, setSectionId] = useState<string>();
  const selectedSection = sections.find((section) => section.id === sectionId);

  useEffect(() => {
    let active = true;
    Promise.all(sections.map(async (section) => {
      const sessions = (await listSessions(section.id)).filter((session) => session.status === "Completed");
      const stats = await Promise.all(sessions.map((session) => getSessionAttendanceStats(session.id)));
      return { section, completed: sessions.length, present: stats.reduce((sum, item) => sum + item.present, 0),
        expected: stats.reduce((sum, item) => sum + item.expected, 0) };
    })).then((reports) => { if (active) setRows(reports); }).catch((reason) => { if (active) setError(String(reason)); });
    return () => { active = false; };
  }, [sections]);

  if (selectedSection) return <>
    <Button className="desktop-crumb" appearance="subtle" icon={<ArrowLeftRegular />} onClick={() => setSectionId(undefined)}>
      Back to reports
    </Button>
    <Suspense fallback={<Spinner label="Loading report" />}>
      <ReportsView key={selectedSection.id} sectionId={selectedSection.id} sectionName={selectedSection.name} />
    </Suspense>
  </>;

  return <>
    <header className="desktop-heading"><h1>Reports</h1></header>
    {error ? <p role="alert">{error}</p> : !rows ? <Spinner label="Loading section reports" /> :
      <div className="desktop-table"><table>
        <thead><tr><th>Section</th><th>Completed sessions</th><th>Check-ins</th><th>Attendance rate</th></tr></thead>
        <tbody>
          {rows.map(({ section, completed, present, expected }) => <tr key={section.id}>
            <td><button className="desktop-link" onClick={() => setSectionId(section.id)}>{section.name}</button></td>
            <td>{completed}</td><td>{present} of {expected}</td>
            <td>{expected ? `${Math.round(100 * present / expected)}%` : "\u2014"}</td>
          </tr>)}
          {rows.length === 0 && <tr><td className="desktop-empty" colSpan={4}>No sections yet.</td></tr>}
        </tbody>
      </table></div>}
  </>;
}
