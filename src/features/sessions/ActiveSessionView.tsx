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
import QRDisplay from "./components/QRDisplay";
import {
  getActiveSession,
  getQrChallenge,
  getQrChallengeExpiry,
  invalidateQrChallenge,
  type QrChallengeResponse,
  type QrChallengeExpiryResponse,
} from "./lib/qrService";
import {
  getSessionAttendanceStats,
  getSessionRecentCheckins,
  getSessionNotCheckedIn,
  type SessionAttendanceStats,
  type AttendanceRecord,
  type NotCheckedInAttendee,
} from "./lib/attendanceService";
import type { Session as SessionModel } from "./lib/sessionModel";
import { listen } from "@tauri-apps/api/event";
import "./ActiveSession.css";

interface ActiveSessionViewProps {
  sessionId: string;
  onClose: () => void;
}

export default function ActiveSessionView({
  sessionId,
  onClose,
}: ActiveSessionViewProps) {
  const [session, setSession] = useState<SessionModel | null>(null);
  const [challenge, setChallenge] = useState<QrChallengeResponse | null>(null);
  const [expiry, setExpiry] = useState<QrChallengeExpiryResponse | null>(null);
  const [attendanceStats, setAttendanceStats] = useState<SessionAttendanceStats | null>(null);
  const [recentCheckins, setRecentCheckins] = useState<AttendanceRecord[]>([]);
  const [notCheckedIn, setNotCheckedIn] = useState<NotCheckedInAttendee[]>([]);
  const [mode, setMode] = useState<"standard" | "fullscreen">("standard");
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [pollInterval, setPollInterval] = useState<ReturnType<typeof setInterval> | null>(null);

  const loadSession = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const active = await getActiveSession();
      if (!active || active.id !== sessionId) {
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
    if (!session) return;
    try {
      const [challengeData, expiryData] = await Promise.all([
        getQrChallenge(session.id),
        getQrChallengeExpiry(session.id),
      ]);
      setChallenge(challengeData);
      setExpiry(expiryData);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load QR challenge");
    }
  }, [session]);

  const loadAttendanceStats = useCallback(async () => {
    if (!session) return;
    try {
      const [stats, checkins, notCheckedIn] = await Promise.all([
        getSessionAttendanceStats(session.id),
        getSessionRecentCheckins(session.id, 10),
        getSessionNotCheckedIn(session.id),
      ]);
      setAttendanceStats(stats);
      setRecentCheckins(checkins);
      setNotCheckedIn(notCheckedIn);
    } catch (err) {
      console.warn("Failed to load attendance data:", err);
    }
  }, [session]);

  const loadAllData = useCallback(async () => {
    await loadSession();
    if (session) {
      await loadChallenge();
      await loadAttendanceStats();
    }
  }, [session, loadSession, loadChallenge, loadAttendanceStats]);

  // Listen for attendance-recorded Tauri events for real-time updates
  useEffect(() => {
    const unlisten = listen("attendance-recorded", (event) => {
      const payload = event.payload as { session_id?: string };
      if (payload.session_id === sessionId) {
        loadAttendanceStats();
      }
    });

    return () => {
      unlisten.then(() => {
        // Listener unsubscribed
      });
    };
  }, [sessionId, loadAttendanceStats]);

  useEffect(() => {
    loadAllData();

    // Poll for challenge expiry and attendance updates every 5 seconds
    const interval = setInterval(() => {
      loadChallenge();
      loadAttendanceStats();
    }, 5000);
    setPollInterval(interval);

    return () => {
      if (pollInterval) clearInterval(pollInterval);
    };
  }, [loadAllData, loadChallenge, loadAttendanceStats, pollInterval]);

  const handlePause = useCallback(async () => {
    if (!session) return;
    try {
      await invalidateQrChallenge(session.id);
      const { changeSessionStatus } = await import("./lib/sessionService");
      await changeSessionStatus(session.id, "Paused");
      setError(null);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to pause session");
    }
  }, [session, onClose]);

  const handleResume = useCallback(async () => {
    if (!session) return;
    try {
      const { changeSessionStatus } = await import("./lib/sessionService");
      await changeSessionStatus(session.id, "In Progress");
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to resume session");
    }
  }, [session]);

  const handleEnd = useCallback(async () => {
    if (!session) return;
    try {
      await invalidateQrChallenge(session.id);
      const { changeSessionStatus } = await import("./lib/sessionService");
      await changeSessionStatus(session.id, "Completed");
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to end session");
    }
  }, [session, onClose]);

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

  if (loading) {
    return (
      <div className="view active-session">
        <div style={{ padding: 24, textAlign: "center" }}>
          <div style={{ fontSize: 14, color: "#605e5c" }}>Loading session…</div>
        </div>
      </div>
    );
  }

  if (error || !session) {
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
                backgroundColor: "#fdecea",
                color: "#c42b29",
                padding: "12px 24px",
                border: "1px solid #f1bab5",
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

  const secondsRemaining = expiry?.seconds_remaining ?? 0;
  const isExpired = expiry?.is_expired ?? true;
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
          {session.location || ""} · {session.status}
        </p>
      </div>

      {error && (
        <div
          style={{
            backgroundColor: "#fdecea",
            color: "#c42b29",
            padding: "12px 24px",
            border: "1px solid #f1bab5",
            borderRadius: 4,
            marginBottom: 16,
          }}
        >
          {error}
        </div>
      )}

      <div className="active-session-content">
        {/* QR Display Section */}
        <div className="qr-section">
          <QRDisplay
            challenge={challenge}
            secondsRemaining={secondsRemaining}
            isExpired={isExpired}
            mode={mode}
            onToggleFullscreen={handleToggleFullscreen}
            onExitFullscreen={handleExitFullscreen}
          />
        </div>

        {/* Controls Section */}
        <div className="controls-section">
          <div className="controls-row">
            {session.status === "In Progress" && (
              <Button
                icon={<PauseRegular />}
                appearance="subtle"
                onClick={handlePause}
                disabled={loading}
              >
                Pause Session
              </Button>
            )}
            {session.status === "Paused" && (
              <Button
                icon={<PlayRegular />}
                appearance="primary"
                onClick={handleResume}
                disabled={loading}
              >
                Resume Session
              </Button>
            )}
            <Button
              icon={<CheckmarkRegular />}
              appearance="subtle"
              onClick={handleEnd}
              disabled={loading}
            >
              End Session
            </Button>
          </div>
        </div>

        {/* Attendance Overview Section */}
        <div className="attendance-section">
          <h2 className="section-title">Attendance Overview</h2>
          {stats ? (
            <div className="attendance-stats">
              <div className="stat-card">
                <div className="stat-value">{stats.expected}</div>
                <div className="stat-label">Expected</div>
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
              <p style={{ color: "#605e5c", fontSize: 14 }}>
                Loading attendance data…
              </p>
            </div>
          )}

          {stats && stats.expected > 0 && (
            <div className="not-checked-in">
              <h3 className="subsection-title">Not Yet Checked In</h3>
              {notCheckedIn.length === 0 ? (
                <p style={{ color: "#605e5c", fontSize: 14 }}>
                  All eligible attendees have checked in.
                </p>
              ) : (
                <table className="data-table">
                  <thead>
                    <tr>
                      <th>Attendee</th>
                      <th>ID</th>
                    </tr>
                  </thead>
                  <tbody>
                    {notCheckedIn.map((a) => (
                      <tr key={a.id}>
                        <td>{a.fullName}</td>
                        <td>{a.attendeeCode}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          )}
        </div>

        {/* Recent Check-ins Section */}
        <div className="checkins-section">
          <h2 className="section-title">Recent Check-ins</h2>
          {recentCheckins.length === 0 ? (
            <div className="empty-checkins">
              <p style={{ color: "#605e5c", fontSize: 14 }}>
                No check-ins recorded yet.
              </p>
              <p style={{ color: "#605e5c", fontSize: 12, marginTop: 8 }}>
                Check-in records will appear when attendees verify via the QR challenge.
              </p>
            </div>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Attendee</th>
                  <th>Check-in Time</th>
                </tr>
              </thead>
              <tbody>
                {recentCheckins.map((record) => (
                  <tr key={record.id}>
                    <td>{record.attendeeId}</td>
                    <td>{new Date(record.checkedInAt).toLocaleTimeString()}</td>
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
