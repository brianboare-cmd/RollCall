import { useState, useEffect, useCallback } from "react";
import { listAttendees } from "../attendees/lib/attendeeService";
import { listSessions } from "../sessions/lib/sessionService";
import type { Session } from "../sessions/lib/sessionModel";
import type { Attendee } from "../attendees/lib/attendeeModel";
import SummaryCard from "./components/SummaryCard";
import RecentSessionsTable from "./components/RecentSessionsTable";
import QuickActions from "./components/QuickActions";

export default function DashboardView() {
  const [attendees, setAttendees] = useState<Attendee[]>([]);
  const [sessions, setSessions] = useState<Session[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const [attendeeData, sessionData] = await Promise.all([
        listAttendees(),
        listSessions(),
      ]);
      setAttendees(attendeeData);
      setSessions(sessionData);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load dashboard data");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    loadData();
  }, [loadData]);

  const totalAttendees = attendees.length;

  // Only count completed sessions for historical attendance rate
  const completedSessions = sessions.filter((s) => s.status === "Completed");
  const sessionsHeld = completedSessions.length;

  // Attendance rate — no check-in tracking yet, so show 0%
  const attendanceRate = 0;

  if (loading) {
    return (
      <div className="view dashboard dashboard-page">
        <div className="view-header">
          <h1 className="view-heading">Dashboard</h1>
          <p className="view-subtitle">
            An overview of your attendance activities.
          </p>
        </div>
        <div className="muted">Loading data…</div>
      </div>
    );
  }

  if (error) {
    return (
      <div className="view dashboard dashboard-page">
        <div className="view-header">
          <h1 className="view-heading">Dashboard</h1>
          <p className="view-subtitle">
            An overview of your attendance activities.
          </p>
        </div>
        <div
          style={{
            backgroundColor: "#fdecea",
            color: "#c42b29",
            padding: "12px 24px",
            border: "1px solid #f1bab5",
            borderRadius: "4px",
            marginBottom: "16px",
          }}
        >
          {error}
        </div>
      </div>
    );
  }

  return (
    <div className="view dashboard dashboard-page">
      <div className="view-header">
        <h1 className="view-heading">Dashboard</h1>
        <p className="view-subtitle">
          An overview of your attendance activities.
        </p>
      </div>

      {/* Statistics row */}
      <div className="stats-row">
        <SummaryCard
          title="Total Attendees"
          value={totalAttendees}
          subtitle="Registered attendees"
        />
        <SummaryCard
          title="Sessions Held"
          value={sessionsHeld}
          subtitle="Completed sessions"
        />
        <SummaryCard
          title="Attendance Records"
          value={0}
          subtitle="Total check-ins"
        />
        <SummaryCard
          title="Attendance Rate"
          value={`${attendanceRate}%`}
          subtitle="Completed sessions"
        />
      </div>

      {/* Recent Sessions */}
      <RecentSessionsTable sessions={sessions} />

      {/* Quick Actions */}
      <QuickActions />
    </div>
  );
}
