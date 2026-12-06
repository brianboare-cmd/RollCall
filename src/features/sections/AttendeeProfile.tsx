import { useEffect, useState } from "react";
import { Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Spinner } from "@fluentui/react-components";
import { getAttendeeAttendanceRecords } from "../sessions/lib/attendanceService";
import { listSessions } from "../sessions/lib/sessionService";
import type { RosterEntry, Section } from "./sectionService";

interface Props {
  person: RosterEntry;
  section: Section;
  onClose: () => void;
  onEdit: () => void;
  onDevices: () => void;
}

export default function AttendeeProfile({ person, section, onClose, onEdit, onDevices }: Props) {
  const { attendee, enrolled } = person;
  const [history, setHistory] = useState<{ name: string; date: string; checkedInAt: string; id: string }[]>();
  const [error, setError] = useState("");

  useEffect(() => {
    let current = true;
    Promise.all([listSessions(section.id), getAttendeeAttendanceRecords(attendee.id)]).then(([meetings, records]) => {
      if (!current) return;
      const names = new Map(meetings.map((meeting) => [meeting.id, meeting]));
      setHistory(records.flatMap((record) => {
        const meeting = names.get(record.sessionId);
        return meeting ? [{ name: meeting.name, date: meeting.date, checkedInAt: record.checkedInAt, id: record.id }] : [];
      }));
    }).catch((reason) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, [section.id, attendee.id]);

  return <Dialog open onOpenChange={(_, data) => { if (!data.open) onClose(); }}>
    <DialogSurface>
      <DialogBody>
        <DialogTitle>{attendee.fullName}</DialogTitle>
        <DialogContent>
          <p>{section.name}</p>
          <dl>
            <dt>Attendee ID</dt><dd>{attendee.attendeeCode}</dd>
            {attendee.email && <><dt>Email</dt><dd>{attendee.email}</dd></>}
            <dt>Roster status</dt><dd>{attendee.status}</dd>
            <dt>Phone enrollment</dt><dd>{enrolled ? "Enrolled" : "Not enrolled"}</dd>
          </dl>
          <h3>Attendance in this section</h3>
          {error ? <p role="alert">{error}</p> : !history ? <Spinner size="small" label="Loading attendance" />
            : history.length === 0 ? <p>No check-ins for this section yet.</p>
            : <div className="desktop-table"><table>
              <thead><tr><th>Session</th><th>Date</th><th>Check-in</th></tr></thead>
              <tbody>{history.map((record) => <tr key={record.id}><td>{record.name}</td><td>{record.date}</td>
                <td>{new Intl.DateTimeFormat(undefined, { timeStyle: "short" }).format(new Date(record.checkedInAt))}</td></tr>)}</tbody>
            </table></div>}
        </DialogContent>
        <DialogActions>
          <Button onClick={onClose}>Close</Button>
          <Button onClick={onDevices}>Manage device</Button>
          <Button appearance="primary" onClick={onEdit}>Edit attendee</Button>
        </DialogActions>
      </DialogBody>
    </DialogSurface>
  </Dialog>;
}
