import { Button } from "@fluentui/react-components";
import { EditRegular, DeleteRegular, PlayRegular, PauseRegular, CheckmarkRegular, ScanRegular } from "@fluentui/react-icons";
import { type Session, VALID_SESSION_TRANSITIONS } from "../lib/sessionModel";

interface SessionTableProps {
  sessions: Session[];
  onEdit: (session: Session) => void;
  onDelete: (session: Session) => void;
  onStart: (session: Session) => void;
  onPause: (session: Session) => void;
  onResume: (session: Session) => void;
  onComplete: (session: Session) => void;
  onCancel: (session: Session) => void;
  onViewQr: (session: Session) => void;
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
  onEdit,
  onDelete,
  onStart,
  onPause,
  onResume,
  onComplete,
  onCancel,
  onViewQr,
}: SessionTableProps) {
  const hasSessions = sessions.length > 0;

  return (
    <div className="session-table-wrapper">
      {!hasSessions ? (
        <div className="session-empty-state">
          <h2 className="session-empty-title">No sessions found</h2>
          <p className="session-empty-description">
            Create your first attendance session to get started.
          </p>
        </div>
      ) : (
        <table className="data-table sessions-table">
          <thead>
            <tr>
              <th className="col-name">Session name</th>
              <th className="col-date">Date</th>
              <th className="col-time">Start time</th>
              <th className="col-status">Status</th>
              <th className="col-actions">Actions</th>
            </tr>
          </thead>
          <tbody>
            {sessions.map((session) => {
              const availableActions = getAvailableActions(session);
              return (
                <tr key={session.id}>
                  <td className="col-name">{session.name}</td>
                  <td className="col-date">{session.date}</td>
                  <td className="col-time">{session.startTime}</td>
                  <td className="col-status">{session.status}</td>
                  <td className="col-actions">
                    <div className="session-actions-cell">
                      <Button
                        icon={<EditRegular className="session-action-icon" />}
                        title="Edit session"
                        appearance="subtle"
                        onClick={() => onEdit(session)}
                      />
                      {session.status === "In Progress" && (
                        <Button
                          icon={<ScanRegular className="session-action-icon" />}
                          title="View QR display"
                          appearance="subtle"
                          onClick={() => onViewQr(session)}
                        />
                      )}
{hasAction(availableActions, "start") && (
                      <Button
                        icon={<PlayRegular className="session-action-icon" />}
                        title="Start session"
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
                          icon={<DeleteRegular className="session-action-icon" />}
                          title="Cancel session"
                          appearance="subtle"
                          onClick={() => onCancel(session)}
                        />
                      )}
                      <Button
                        icon={<DeleteRegular className="session-action-icon" />}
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
