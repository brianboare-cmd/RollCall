import { Button } from "@fluentui/react-components";
import { EditRegular, DeleteRegular, DismissCircleRegular, PlayRegular, PauseRegular, CheckmarkRegular, PeopleRegular } from "@fluentui/react-icons";
import { type Session, VALID_SESSION_TRANSITIONS } from "../lib/sessionModel";
import { formatSessionDate } from "../lib/sessionList";

interface SessionTableProps {
  sessions: Session[];
  sectionNames: Record<string, { name: string }>;
  checkinCounts: Record<string, number | null>;
  filtering: boolean;
  starting: boolean;
  onEdit: (session: Session) => void;
  onDelete: (session: Session) => void;
  onStart: (session: Session) => void;
  onPause: (session: Session) => void;
  onResume: (session: Session) => void;
  onComplete: (session: Session) => void;
  onCancel: (session: Session) => void;
  onViewResults: (session: Session) => void;
  onOpenAttendance: (session: Session) => void;
}

function getAvailableActions(session: Session): { label: string; action: "start" | "pause" | "resume" | "complete" | "cancel" }[] {
  return VALID_SESSION_TRANSITIONS.filter((t) => t.from === session.status).map((t) => {
    return { label: t.label, action: t.label.toLowerCase() as "start" | "pause" | "resume" | "complete" | "cancel" };
  });
}

function hasAction(actions: { label: string; action: "start" | "pause" | "resume" | "complete" | "cancel" }[], action: "start" | "pause" | "resume" | "complete" | "cancel"): boolean {
  return actions.some((a) => a.action === action);
}

export default function SessionTable({
  sessions,
  sectionNames,
  checkinCounts,
  filtering,
  starting,
  onEdit,
  onDelete,
  onStart,
  onPause,
  onResume,
  onComplete,
  onCancel,
  onOpenAttendance,
  onViewResults,
}: SessionTableProps) {
  const hasSessions = sessions.length > 0;

  return (
    <div className="session-table-wrapper">
      {!hasSessions ? (
        <div className="session-empty-state">
          <h2 className="session-empty-title">No sessions found</h2>
          <p className="session-empty-description">
            {filtering ? "Try a different date or start time." : "Create your first attendance session to get started."}
          </p>
        </div>
      ) : (
        <table className="data-table sessions-table">
          <thead>
            <tr>
              <th className="col-name">Session name</th>
              <th className="col-date">Date</th>
              <th className="col-time">Start time</th>
              <th className="col-checkins">Checked in</th>
              <th className="col-actions">Actions</th>
            </tr>
          </thead>
          <tbody>
            {sessions.map((session) => {
              const availableActions = getAvailableActions(session);
              return (
                <tr key={session.id}>
                  <td className="col-name">{session.status === "Completed"
                    ? <button className="desktop-link" onClick={() => onViewResults(session)}>{session.name}</button>
                    : session.status === "In Progress" || session.status === "Paused"
                      ? <button className="desktop-link" onClick={() => onOpenAttendance(session)}>{session.name}</button>
                      : session.name}
                    {sectionNames[session.id] && <span className="session-section-name">{sectionNames[session.id].name}</span>}
                  </td>
                  <td className="col-date"><time dateTime={session.date}>{formatSessionDate(session.date)}</time></td>
                  <td className="col-time">{session.startTime.slice(0, 5)}</td>
                  <td className="col-checkins">{checkinCounts[session.id]?.toLocaleString() ?? "—"}</td>
                  <td className="col-actions">
                    <div className="session-actions-cell">
                      <Button
                        icon={<EditRegular className="session-action-icon" />}
                        title="Edit session"
                        appearance="subtle"
                        onClick={() => onEdit(session)}
                      />
                      {(session.status === "In Progress" || session.status === "Paused") && (
                        <Button
                          icon={<PeopleRegular className="session-action-icon" />}
                          title="Open attendance"
                          appearance="subtle"
                          onClick={() => onOpenAttendance(session)}
                        />
                      )}
                      {hasAction(availableActions, "start") && (
                      <Button
                        icon={<PlayRegular className="session-action-icon" />}
                        title="Start session"
                        disabled={starting}
                        appearance="subtle"
                        onClick={() => onStart(session)}
                      />
                    )}
                      {hasAction(availableActions, "pause") && (
                        <Button
                          icon={<PauseRegular className="session-action-icon" />}
                          title="Pause session"
                          appearance="subtle"
                          onClick={() => onPause(session)}
                        />
                      )}
                      {hasAction(availableActions, "resume") && (
                        <Button
                          icon={<PlayRegular className="session-action-icon" />}
                          title="Resume session"
                          appearance="subtle"
                          onClick={() => onResume(session)}
                        />
                      )}
                      {hasAction(availableActions, "complete") && (
                        <Button
                          icon={<CheckmarkRegular className="session-action-icon" />}
                          title="Complete session"
                          appearance="subtle"
                          onClick={() => onComplete(session)}
                        />
                      )}
                      {hasAction(availableActions, "cancel") && (
                        <Button
                          icon={<DismissCircleRegular className="session-action-icon" />}
                          aria-label="Cancel session"
                          title="Cancel session"
                          appearance="subtle"
                          onClick={() => onCancel(session)}
                        />
                      )}
                      <Button
                        icon={<DeleteRegular className="session-action-icon" />}
                        aria-label="Delete session"
                        title="Delete session"
                        appearance="subtle"
                        onClick={() => onDelete(session)}
                      />
                    </div>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      )}
    </div>
  );
}
