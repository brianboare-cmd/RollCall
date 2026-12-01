/**
 * ActiveSessionView — Dedicated active session interface for Phase 1 QR attendance.
 *
 * Accessible from the Sessions view when a session is In Progress.
 * Displays session info, QR code, countdown, pause/resume/end controls,
 * and attendance overview (empty until mobile verification is implemented).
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
import type { Session as SessionModel } from "./lib/sessionModel";
import type { Attendee } from "../attendees/lib/attendeeModel";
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
  const [eligibleAttendees, setEligibleAttendees] = useState<Attendee[]>([]);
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

  const loadEligibleAttendees = useCallback(async () => {
    if (!session) return;
    try {
      // Use the existing session service to get eligible attendees
      const { getSessionAttendees } = await import("./lib/sessionService");
      const attendees = await getSessionAttendees(session.id);
      setEligibleAttendees(
        attendees.map((a) => ({
          id: a.id,
          attendeeCode: a.attendeeCode,
          fullName: a.fullName,
          email: a.email,
          phone: a.phone,
          organisation: a.organisation,
          department: a.department,
          status: a.status as "Active" | "Inactive",
          registrationDate: a.registrationDate,
          createdAt: "",
          updatedAt: null,
        }))
      );
    } catch (err) {
      // Non-fatal: attendance overview will show empty state
      console.warn("Failed to load eligible attendees:", err);
    }
  }, [session]);

  useEffect(() => {
    loadSession();
    loadChallenge();
    loadEligibleAttendees();

    // Poll for challenge expiry updates every 5 seconds
    const interval = setInterval(() => {
      loadChallenge();
    }, 5000);
    setPollInterval(interval);

    return () => {
      if (pollInterval) clearInterval(pollInterval);
    };
  }, [loadSession, loadChallenge, loadEligibleAttendees, pollInterval]);

  const handlePause = useCallback(async () => {
    if (!session) return;
    try {
      await invalidateQrChallenge(session.id);
      // Change session status to Paused via existing service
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
      // Fresh challenge will be generated on next poll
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
          <p className="section-subtitle">
            Eligible attendees for this session.
          </p>
          {eligibleAttendees.length === 0 ? (
            <div className="empty-attendance">
              <p style={{ color: "#605e5c", fontSize: 14 }}>
                No eligible attendees assigned yet.
              </p>
              <p style={{ color: "#605e5c", fontSize: 12, marginTop: 8 }}>
                Attendee check-in will be available when mobile verification is implemented.
              </p>
            </div>
          ) : (
            <table className="data-table">
              <thead>
                <tr>
                  <th>Attendee</th>
                  <th>ID</th>
                  <th>Status</th>
                </tr>
              </thead>
              <tbody>
                {eligibleAttendees.map((a) => (
                  <tr key={a.id}>
                    <td>{a.fullName}</td>
                    <td>{a.attendeeCode}</td>
                    <td>{a.status}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          )}
        </div>

        {/* Recent Check-ins Section (empty until mobile verification) */}
        <div className="checkins-section">
          <h2 className="section-title">Recent Check-ins</h2>
          <p className="section-subtitle">
            Check-in history for this session.
          </p>
          <div className="empty-checkins">
            <p style={{ color: "#605e5c", fontSize: 14 }}>
              No check-ins recorded yet.
            </p>
            <p style={{ color: "#605e5c", fontSize: 12, marginTop: 8 }}>
              Check-in records will appear when attendees verify via the QR challenge.
            </p>
          </div>
        </div>
      </div>
    </div>
  );
}
