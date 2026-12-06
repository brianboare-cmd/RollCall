import { useEffect, useState } from "react";
import { Button, Spinner } from "@fluentui/react-components";
import { ArrowDownloadRegular, ArrowLeftRegular } from "@fluentui/react-icons";
import { downloadCsv, encodeCsvRow } from "../../../lib/csvDownload";
import { getSessionAttendanceRecords, attendanceSourceLabel, type AttendanceRecord } from "../lib/attendanceService";
import { getSessionAttendees } from "../lib/sessionService";
import type { Session } from "../lib/sessionModel";

const checkInTime = new Intl.DateTimeFormat(undefined, { timeStyle: "short" });

export default function SessionResults({ session, sectionName, onBack }: { session: Session; sectionName?: string; onBack: () => void }) {
  const [results, setResults] = useState<{ people: Awaited<ReturnType<typeof getSessionAttendees>>; records: AttendanceRecord[] }>();
  const [error, setError] = useState("");
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    let current = true;
    Promise.all([getSessionAttendees(session.id), getSessionAttendanceRecords(session.id)]).then(([people, records]) => {
      if (current) setResults({ people, records });
    }).catch((reason) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, [session.id, retry]);

  const eligible = new Map(results?.people.map((attendee) => [attendee.id, attendee]));
  const checkedIn = new Set(results?.records.map((record) => record.attendeeId));
  const absent = results?.people.filter((attendee) => !checkedIn.has(attendee.id)) ?? [];
  const present = results?.records.map((record) => {
    const attendee = eligible.get(record.attendeeId);
    return { ...record, name: record.attendeeName || attendee?.fullName || record.attendeeId, code: attendee?.attendeeCode ?? "" };
  }) ?? [];

  function downloadAttendance() {
    const header = ["Section", "Session", "Session date", "Full name", "Attendee ID", "Check-in timestamp", "Method"];
    const rows = present.map((record) => [
      sectionName ?? "", session.name, session.date, record.name, record.code, record.checkedInAt, attendanceSourceLabel(record.source),
    ]);
    const name = session.name.trim().replace(/[^\p{L}\p{N}_-]+/gu, "-").slice(0, 80).replace(/^-+|-+$/g, "");
    downloadCsv("\ufeff" + [header, ...rows].map(encodeCsvRow).join("\r\n") + "\r\n",
      `attendance-${session.date}${name && `-${name}`}.csv`);
  }

  return <section>
    <Button appearance="subtle" icon={<ArrowLeftRegular />} onClick={onBack}>Back to sessions</Button>
    <header className="session-results-header">
      <div><h2>{session.name}</h2><p>{session.date} · {session.status}</p></div>
      <Button appearance="primary" icon={<ArrowDownloadRegular />} onClick={downloadAttendance} disabled={!results}>
        Download attendance CSV
      </Button>
    </header>
    {session.expectedAttendees !== null && <p>Planned headcount: {session.expectedAttendees}</p>}
    {error ? <p role="alert">{error} <Button onClick={() => { setError(""); setRetry((value) => value + 1); }}>Try again</Button></p> : !results ? <Spinner label="Loading attendance" /> : <>
      <h3>Session attendance</h3>
      <p><strong>{present.length} of {present.length + absent.length}</strong> checked in</p>
      <div className="desktop-table"><table>
        <thead><tr><th>Name</th><th>Attendee ID</th><th>Attendance</th><th>Check-in time</th><th>Method</th></tr></thead>
        <tbody>
          {present.map((record) => <tr key={record.id}><td>{record.name}</td><td>{record.code || "—"}</td><td>Present</td>
            <td>{checkInTime.format(new Date(record.checkedInAt))}</td><td>{attendanceSourceLabel(record.source)}</td></tr>)}
          {absent.map((attendee) => <tr key={attendee.id}><td>{attendee.fullName}</td><td>{attendee.attendeeCode}</td><td>Absent</td>
            <td>—</td><td>—</td></tr>)}
          {!present.length && !absent.length && <tr><td colSpan={5} className="desktop-empty">No attendance to show for this session.</td></tr>}
        </tbody>
      </table></div>
    </>}
  </section>;
}
