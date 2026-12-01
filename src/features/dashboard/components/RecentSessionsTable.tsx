import type { Session } from "../../sessions/lib/sessionModel";

interface RecentSessionsTableProps {
  sessions: Session[];
}

export default function RecentSessionsTable({
  sessions,
}: RecentSessionsTableProps) {
  const hasSessions = sessions.length > 0;

  return (
    <div className="recent-sessions">
      <div className="section-header">
        <h2 className="section-title">Recent Sessions</h2>
        <p className="section-subtitle">
          View and manage your attendance sessions.
        </p>
      </div>

      {!hasSessions ? (
        <div className="empty-state">
          <p className="empty-state-message">
            No sessions have been created yet.
          </p>
          <p className="empty-state-hint">
            Create your first session to get started.
          </p>
        </div>
      ) : (
        <table className="data-table">
          <thead>
            <tr>
              <th>Session Name</th>
              <th>Date</th>
              <th>Time</th>
              <th>Eligible Attendees</th>
              <th>Status</th>
            </tr>
          </thead>
          <tbody>
            {sessions.map((session) => (
              <tr key={session.id}>
                <td>{session.name}</td>
                <td>{session.date}</td>
                <td>{session.startTime}</td>
                <td>{session.eligibleAttendeeIds.length}</td>
                <td>
                  <span
                    className={`session-status ${
                      session.status === "Completed"
                        ? "session-status--completed"
                        : session.status === "In Progress"
                        ? "session-status--in-progress"
                        : "session-status--scheduled"
                    }`}
                  >
                    {session.status}
                  </span>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}
