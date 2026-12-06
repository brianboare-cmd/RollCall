/**
 * ActiveSessionView — Dedicated active session interface for RollCall.
 *
 * Accessible from the Sessions view when a session is In Progress.
 * Displays session info, QR code, countdown, pause/resume/end controls,
 * and live attendance overview with real-time check-in data.
 */

import {
  useState,
  useEffect,
  useCallback,
} from "react";
import { Button } from "@fluentui/react-components";
import { PauseRegular, PlayRegular, CheckmarkRegular, ChevronLeftRegular } from "@fluentui/react-icons";
import { changeSessionStatus, getSession } from "./lib/sessionService";
import QRDisplay from "./components/QRDisplay";
import SessionLocationSettings from "./components/SessionLocationSettings";
import {
  getQrChallenge,
  invalidateQrChallenge,
  type QrChallengeResponse,
} from "./lib/qrService";
import {
  getSessionAttendanceStats,
  getSessionAttendanceRecords,
  getSessionNotCheckedIn,
  recordManualCheckin,
  attendanceSourceLabel,
  type SessionAttendanceStats,
  type AttendanceRecord,
  type NotCheckedInAttendee,
} from "./lib/attendanceService";
import type { Session as SessionModel } from "./lib/sessionModel";
import { listen } from "@tauri-apps/api/event";
import "./ActiveSession.css";

interface ActiveSessionViewProps {
  sessionId: string;
  sectionName?: string;
  onClose: () => void;
  onCompleted: (session: SessionModel) => void;
}

export default function ActiveSessionView({
  sessionId,
  sectionName,
  onClose,
  onCompleted,
}: ActiveSessionViewProps) {
  const [session, setSession] = useState<SessionModel | null>(null);
  const [challenge, setChallenge] = useState<QrChallengeResponse | null>(null);
  const [clock, setClock] = useState(Date.now);
  const [attendanceStats, setAttendanceStats] = useState<SessionAttendanceStats | null>(null);
  const [checkins, setCheckins] = useState<AttendanceRecord[]>([]);
  const [notCheckedIn, setNotCheckedIn] = useState<NotCheckedInAttendee[]>([]);
  const [mode, setMode] = useState<"standard" | "fullscreen">("standard");
  const [loading, setLoading] = useState(true);
  const [checkinPending, setCheckinPending] = useState<string | null>(null);
  const [checkinNotice, setCheckinNotice] = useState("");
  const [checkinError, setCheckinError] = useState("");
  const [ending, setEnding] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const loadSession = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const active = await getSession(sessionId);
      if (!active || (active.status !== "In Progress" && active.status !== "Paused")) {
        setError("Session is no longer active");
        return;
      }
      setSession(active);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load session");
    } finally {
      setLoading(false);
    }
  }, [sessionId]);

  const loadChallenge = useCallback(async () => {
    if (!session || session.status !== "In Progress") return;
    try {
      const next = await getQrChallenge(session.id);
      setChallenge((previous) => previous?.challenge_id === next.challenge_id ? previous : next);
      setClock(Date.now());
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load QR challenge");
    }
  }, [session]);

  const loadAttendanceStats = useCallback(async () => {
    if (!session) return;
    try {
      const [stats, checkins, notCheckedIn] = await Promise.all([
        getSessionAttendanceStats(session.id),
        getSessionAttendanceRecords(session.id),
        getSessionNotCheckedIn(session.id),
      ]);
      setAttendanceStats(stats);
      setCheckins(checkins);
      setNotCheckedIn(notCheckedIn);
    } catch (err) {
      console.warn("Failed to load attendance data:", err);
    }
  }, [session]);

  useEffect(() => { void loadSession(); }, [loadSession]);

  useEffect(() => {
    if (!session) return;
    void loadChallenge();
    void loadAttendanceStats();
    const unlisten = listen("attendance-recorded", (event) => {
      const payload = event.payload as { session_id?: string };
      if (payload.session_id === sessionId) void loadAttendanceStats();
    });
    const interval = window.setInterval(() => {
      void loadChallenge();
      void loadAttendanceStats();
    }, 5000);
    return () => {
      window.clearInterval(interval);
      void unlisten.then((unsubscribe) => unsubscribe());
    };
  }, [session, sessionId, loadChallenge, loadAttendanceStats]);

  const handlePause = useCallback(async () => {
    if (!session) return;
    try {
      await invalidateQrChallenge(session.id);
      await changeSessionStatus(session.id, "Paused");
      setChallenge(null);
      await loadSession();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to pause session");
    }
  }, [session, loadSession]);

  const handleResume = useCallback(async () => {
    if (!session) return;
    try {
      await changeSessionStatus(session.id, "In Progress");
      await loadSession();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to resume session");
    }
  }, [session, loadSession]);

  const handleEnd = useCallback(async () => {
    if (!session || ending || checkinPending) return;
    setEnding(true);
    try {
      await invalidateQrChallenge(session.id);
      onCompleted(await changeSessionStatus(session.id, "Completed"));
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to end session");
      setEnding(false);
    }
  }, [session, ending, checkinPending, onCompleted]);

  async function handleManualCheckin(attendee: NotCheckedInAttendee) {
    if (ending || checkinPending || session?.status !== "In Progress") return;
    setCheckinPending(attendee.id);
    setCheckinNotice("");
    setCheckinError("");
    try {
      const added = await recordManualCheckin(sessionId, attendee.id);
      setCheckinNotice(added ? attendee.fullName + " checked in manually." : attendee.fullName + " is already checked in.");
      await loadAttendanceStats();
    } catch (reason) {
      setCheckinError(String(reason));
    } finally {
      setCheckinPending(null);
    }
  }

  const handleToggleFullscreen = () => {
    setMode((prev) => (prev === "standard" ? "fullscreen" : "standard"));
  };

  const handleExitFullscreen = () => {
    setMode("standard");
  };

  // Handle fullscreen Escape key
  useEffect(() => {
    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && mode === "fullscreen") {
        setMode("standard");
      }
    };
    window.addEventListener("keydown", handleKeyDown);
    return () => window.removeEventListener("keydown", handleKeyDown);
  }, [mode]);

  useEffect(() => {
    const ticker = window.setInterval(() => setClock(Date.now()), 1000);
    return () => window.clearInterval(ticker);
  }, []);

  if (loading) {
    return (
      <div className="view active-session">
        <div style={{ padding: 24, textAlign: "center" }}>
          <div style={{ fontSize: 14, color: "var(--rc-text-secondary)" }}>Loading session…</div>
        </div>
      </div>
    );
  }

  if (!session) {
    return (
      <div className="view active-session">
        <div style={{ padding: 24, display: "flex", flexDirection: "column", alignItems: "center", gap: 12 }}>
          <Button
            icon={<ChevronLeftRegular />}
            appearance="subtle"
            onClick={onClose}
          >
            Back to Sessions
          </Button>
          {error && (
            <div
              style={{
                backgroundColor: "var(--rc-status-error-surface)",
                color: "var(--rc-status-error)",
                padding: "12px 24px",
                border: "1px solid var(--rc-status-error-border)",
                borderRadius: 4,
              }}
            >
              {error}
            </div>
          )}
        </div>
      </div>
    );
  }

  const secondsRemaining = Math.max(0, Math.ceil(((challenge?.payload.exp ?? 0) * 1000 - clock) / 1000));
  const display = <QRDisplay challenge={challenge} secondsRemaining={secondsRemaining} sessionName={session.name}
    sectionName={sectionName} paused={session.status === "Paused"} mode={mode}
    onToggleFullscreen={handleToggleFullscreen} onExitFullscreen={handleExitFullscreen} />;
  if (mode === "fullscreen") return display;
  const stats = attendanceStats;

  return (
    <div className="view active-session active-session-page">
      <div className="view-header">
        <Button
          icon={<ChevronLeftRegular />}
          appearance="subtle"
          onClick={onClose}
        >
          Back to Sessions
        </Button>
        <h1 className="view-heading">{session.name}</h1>
        <p className="view-subtitle">
          {[session.location, session.status].filter(Boolean).join(" \u00b7 ")}
        </p>
      </div>

      {error && (
        <div
          style={{
            backgroundColor: "var(--rc-status-error-surface)",
            color: "var(--rc-status-error)",
            padding: "12px 24px",
            border: "1px solid var(--rc-status-error-border)",
            borderRadius: 4,
            marginBottom: 16,
          }}
        >
          {error}
        </div>
      )}

      <SessionLocationSettings key={sessionId} sessionId={sessionId} />

      <div className="active-session-content">
        <div className="live-session-operator">
        <div className="qr-section">
          {display}
        </div>

        {/* Controls Section */}
        <div className="controls-section">
          <div className="controls-row">
            {session.status === "In Progress" && (
              <Button
                icon={<PauseRegular />}
                appearance="subtle"
                onClick={handlePause}
                disabled={ending || checkinPending !== null}
              >
                Pause Session
              </Button>
            )}
            {session.status === "Paused" && (
              <Button
                icon={<PlayRegular />}
                appearance="primary"
                onClick={handleResume}
                disabled={ending}
              >
                Resume Session
              </Button>
            )}
            <Button
              icon={<CheckmarkRegular />}
              appearance="subtle"
              onClick={handleEnd}
              disabled={ending || checkinPending !== null}
            >
              {ending ? "Ending…" : "End Session"}
            </Button>
          </div>
        </div>

        </div>

        {/* Attendance Overview Section */}
        <div className="attendance-section">
          <h2 className="section-title">Attendance Overview</h2>
          {session.expectedAttendees !== null && <p className="session-venue-note">Planned headcount: {session.expectedAttendees}</p>}
          {stats ? (
            <div className="attendance-stats">
              <div className="stat-card">
                <div className="stat-value">{stats.expected}</div>
                <div className="stat-label">Eligible</div>
              </div>
              <div className="stat-card">
                <div className="stat-value">{stats.present}</div>
                <div className="stat-label">Present</div>
              </div>
              <div className="stat-card">
                <div className="stat-value">{stats.absent}</div>
                <div className="stat-label">Not Checked In</div>
              </div>
              <div className="stat-card">
                <div className="stat-value">{stats.rate.toFixed(1)}%</div>
                <div className="stat-label">Attendance Rate</div>
              </div>
            </div>
          ) : (
            <div className="empty-state">
              <p style={{ color: "var(--rc-text-secondary)", fontSize: 14 }}>
                Loading attendance data…
              </p>
            </div>
          )}

          {stats && stats.expected > 0 && (
            <div className="not-checked-in">
              <h3 className="subsection-title">Not Yet Checked In</h3>
              {checkinNotice && <p role="status">{checkinNotice}</p>}
              {checkinError && <p role="alert">{checkinError}</p>}
              {notCheckedIn.length === 0 ? (
                <p style={{ color: "var(--rc-text-secondary)", fontSize: 14 }}>
                  All eligible attendees have checked in.
                </p>
              ) : (
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Attendee</th>
                      <th>ID</th>
                      {session.status === "In Progress" && <th>Manual check-in</th>}
                    </tr>
                  </thead>
                  <tbody>
                    {notCheckedIn.map((a) => (
                      <tr key={a.id}>
                        <td>{a.fullName}</td>
                        <td>{a.attendeeCode}</td>
                        {session.status === "In Progress" && <td>
                          <Button size="small" disabled={ending || checkinPending !== null}
                            aria-label={"Check in " + a.fullName + " manually"} onClick={() => void handleManualCheckin(a)}>
                            {checkinPending === a.id ? "Saving..." : "Check in"}
                          </Button>
                        </td>}
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          )}
        </div>

        <div className="checkins-section">
          <h2 className="section-title">Checked-in attendees</h2>
          {checkins.length === 0 ? (
            <div className="empty-checkins">
              <p style={{ color: "var(--rc-text-secondary)", fontSize: 14 }}>
                No check-ins recorded yet.
              </p>
              <p style={{ color: "var(--rc-text-secondary)", fontSize: 12, marginTop: 8 }}>
                QR and manual check-ins will appear here.
              </p>
            </div>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Attendee</th>
                  <th>Check-in Time</th>
                  <th>Method</th>
                </tr>
              </thead>
              <tbody>
                {checkins.map((record) => (
                  <tr key={record.id}>
                    <td>{record.attendeeName || record.attendeeId}</td>
                    <td>{new Date(record.checkedInAt).toLocaleTimeString()}</td>
                    <td>{attendanceSourceLabel(record.source)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>
      </div>
    </div>
  );
}
