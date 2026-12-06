import { useState, useMemo, useCallback, useEffect } from "react";
import { Button, Field, Input } from "@fluentui/react-components";
import { ArrowLeftRegular, PeopleRegular } from "@fluentui/react-icons";
import type { Section } from "../sections/sectionService";
import SessionTable from "./components/SessionTable";
import SessionDialog from "./components/SessionDialog";
import SessionConfirmDialog from "./components/SessionConfirmDialog";
import ActiveSessionView from "./ActiveSessionView";
import SessionResults from "./components/SessionResults";
import { Session } from "./lib/sessionModel";
import { getSessionAttendanceStats } from "./lib/attendanceService";
import { newestSessionsFirst } from "./lib/sessionList";
import {
  listSessions,
  listSectionSessions,
  createSession,
  updateSession,
  deleteSession,
  changeSessionStatus,
  startSectionSession,
  type SessionSetup,
} from "./lib/sessionService";
import "./Sessions.css";

interface Props {
  sectionId?: string;
  sectionName?: string;
  sections?: Section[];
  onBack?: () => void;
  initialSessionId?: string;
  createOnEntry?: boolean;
  startOnEntry?: boolean;
  onCloseCurrent?: () => void;
  onOpenAttendees?: () => void;
}

export default function SessionsView({ sectionId, sectionName, sections, onBack, initialSessionId, createOnEntry = false, startOnEntry = false, onCloseCurrent, onOpenAttendees }: Props) {
  const [sessions, setSessions] = useState<Session[]>([]);
  const [sessionSections, setSessionSections] = useState<Record<string, Section>>({});
  const [filterDate, setFilterDate] = useState("");
  const [filterTime, setFilterTime] = useState("");
  const [checkinCounts, setCheckinCounts] = useState<Record<string, number | null>>({});
  const [showSessionDialog, setShowSessionDialog] = useState(createOnEntry);
  const [startOnSave, setStartOnSave] = useState(startOnEntry);
  const [showConfirmDialog, setShowConfirmDialog] = useState(false);
  const [editingSession, setEditingSession] = useState<Session | null>(null);
  const [confirmingSession, setConfirmingSession] = useState<Session | null>(null);
  const [confirmAction, setConfirmAction] = useState<"complete" | "cancel" | "delete">(
    "complete"
  );
  const [activeSessionId, setActiveSessionId] = useState<string | null>(initialSessionId ?? null);
  const [results, setResults] = useState<Session | null>(null);
  const [starting, setStarting] = useState(false);
  const [page, setPage] = useState(1);
  const pageSize = 10;
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const loadSessions = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      if (sections) {
        const entries = await listSectionSessions(sections);
        setSessionSections(Object.fromEntries(entries.map(({ session, section }) => [session.id, section])));
        setSessions(entries.map(({ session }) => session));
      } else {
        setSessions(await listSessions(sectionId));
      }
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load sessions");
    } finally {
      setLoading(false);
    }
  }, [sectionId, sections]);

  useEffect(() => { void loadSessions(); }, [loadSessions]);

  const filteredSessions = useMemo(() => sessions.filter((session) =>
    (!filterDate || session.date === filterDate) &&
    (!filterTime || session.startTime.slice(0, 5) === filterTime)
  ).sort(newestSessionsFirst), [sessions, filterDate, filterTime]);

  const totalPages = Math.max(1, Math.ceil(filteredSessions.length / pageSize));
  const currentPageSessions = useMemo(() => {
    const start = (page - 1) * pageSize;
    return filteredSessions.slice(start, start + pageSize);
  }, [filteredSessions, page, pageSize]);

  useEffect(() => {
    let current = true;
    setCheckinCounts({});
    Promise.all(currentPageSessions.map(async ({ id }) => [
      id, await getSessionAttendanceStats(id).then((stats) => stats.present, () => null),
    ] as const)).then((counts) => { if (current) setCheckinCounts(Object.fromEntries(counts)); });
    return () => { current = false; };
  }, [currentPageSessions]);

  useMemo(() => {
    if (page > totalPages) {
      setPage(totalPages);
    }
  }, [totalPages, page]);

  const handleAdd = useCallback(() => {
    setEditingSession(null);
    setShowSessionDialog(true);
  }, []);

  const handleEdit = useCallback((session: Session) => {
    setEditingSession(session);
    setShowSessionDialog(true);
  }, []);

  const handleDelete = useCallback((session: Session) => {
    setConfirmingSession(session);
    setConfirmAction("delete");
    setShowConfirmDialog(true);
  }, []);

  const handleStart = useCallback(async (session: Session) => {
    if (starting) return;
    setStarting(true);
    setError(null);
    try {
      if (sectionId || sessionSections[session.id]) await startSectionSession(session.id);
      else await changeSessionStatus(session.id, "In Progress");
      setActiveSessionId(session.id);
    } catch (err) {
      setError(String(err));
    } finally {
      setStarting(false);
    }
  }, [starting, sectionId, sessionSections]);

  const handlePause = useCallback(async (session: Session) => {
    try {
      await changeSessionStatus(session.id, "Paused");
      await loadSessions();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to pause session");
    }
  }, [loadSessions]);

  const handleResume = useCallback(async (session: Session) => {
    try {
      await changeSessionStatus(session.id, "In Progress");
      await loadSessions();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to resume session");
    }
  }, [loadSessions]);

  const handleComplete = useCallback((session: Session) => {
    setConfirmingSession(session);
    setConfirmAction("complete");
    setShowConfirmDialog(true);
  }, []);

  const handleCancel = useCallback((session: Session) => {
    setConfirmingSession(session);
    setConfirmAction("cancel");
    setShowConfirmDialog(true);
  }, []);

  const handleOpenAttendance = useCallback((session: Session) => {
    setActiveSessionId(session.id);
  }, []);

  const handleCloseActiveSession = useCallback(() => {
    setActiveSessionId(null);
    onCloseCurrent?.();
    void loadSessions();
  }, [loadSessions, onCloseCurrent]);

  function showCompletedAttendance(session: Session) {
    setResults(session);
    handleCloseActiveSession();
  }

  const handleSave = useCallback(async (session: Session, setup?: SessionSetup) => {
    const saved = editingSession ? await updateSession(session, setup) : await createSession(session, sectionId, setup);
    setSessions((previous) => editingSession
      ? previous.map((item) => item.id === saved.id ? saved : item)
      : [saved, ...previous]);
    setPage(1);
    if (!editingSession && startOnSave) await handleStart(saved);
  }, [editingSession, sectionId, startOnSave, handleStart]);

  const handleConfirmAction = useCallback(async () => {
    if (confirmingSession) {
      try {
        if (confirmAction === "complete") {
          setResults(await changeSessionStatus(confirmingSession.id, "Completed"));
          onCloseCurrent?.();
        } else if (confirmAction === "cancel") {
          await changeSessionStatus(confirmingSession.id, "Cancelled");
        } else {
          await deleteSession(confirmingSession.id);
        }
        setConfirmingSession(null);
        setShowConfirmDialog(false);
        setPage(1);
        await loadSessions();
      } catch (err) {
        setError(err instanceof Error ? err.message : "Failed to update session");
      }
    }
  }, [confirmingSession, confirmAction, onCloseCurrent, loadSessions]);

  if (results) return <SessionResults session={results} sectionName={sectionName ?? sessionSections[results.id]?.name} onBack={() => setResults(null)} />;

  if (activeSessionId) return <ActiveSessionView sectionName={sectionName ?? sessionSections[activeSessionId]?.name} sessionId={activeSessionId}
    onClose={handleCloseActiveSession} onCompleted={showCompletedAttendance} />;

  return (
    <div className="view sessions sessions-page">
      <div className="view-header">
        {onBack && <Button className="desktop-crumb" appearance="subtle" icon={<ArrowLeftRegular />} onClick={onBack}>Back to dashboard</Button>}
        <h1 className="view-heading">Sessions</h1>
        <p className="view-subtitle">{sections ? "Attendance sessions across all sections." : "Create and manage attendance sessions."}</p>
      </div>

      {error && (
        <div
          style={{
            backgroundColor: "var(--rc-status-error-surface)",
            color: "var(--rc-status-error)",
            padding: "12px 24px",
            border: "1px solid var(--rc-status-error-border)",
            borderRadius: "4px",
            marginBottom: "16px",
          }}
        >
          {error}
        </div>
      )}

      <div className="rc-sessions-toolbar">
        <div className="rc-sessions-controls">
          <Field label="Date"><Input type="date" value={filterDate} onChange={(_, data) => { setFilterDate(data.value); setPage(1); }} /></Field>
          <Field label="Time"><Input type="time" value={filterTime} onChange={(_, data) => { setFilterTime(data.value); setPage(1); }} /></Field>
          {(filterDate || filterTime) && <Button appearance="subtle" onClick={() => { setFilterDate(""); setFilterTime(""); setPage(1); }}>Clear filters</Button>}
        </div>
        <div className="rc-sessions-actions">
          {onOpenAttendees && <Button appearance="outline" icon={<PeopleRegular />} onClick={onOpenAttendees}>Attendees</Button>}
          {!sections && <Button
            className="rc-sessions-add"
            icon={<span style={{ fontSize: 16 }}>+</span>}
            appearance="primary"
            onClick={handleAdd}
            disabled={loading}
          >
            New Session
          </Button>}
        </div>
      </div>

      <SessionTable
        sessions={currentPageSessions}
        sectionNames={sessionSections}
        checkinCounts={checkinCounts}
        filtering={Boolean(filterDate || filterTime)}
        starting={starting}
        onEdit={handleEdit}
        onDelete={handleDelete}
        onStart={handleStart}
        onPause={handlePause}
        onResume={handleResume}
        onComplete={handleComplete}
        onCancel={handleCancel}
        onOpenAttendance={handleOpenAttendance}
        onViewResults={setResults}
      />

      {filteredSessions.length > 0 && (
        <div className="pagination">
          <span className="pagination-info">
            Page {page} of {totalPages} ({filteredSessions.length} sessions)
          </span>
          <div className="pagination-controls">
            <Button
              appearance="subtle"
              disabled={page <= 1}
              onClick={() => setPage(page - 1)}
            >
              Previous
            </Button>
            <Button
              appearance="subtle"
              disabled={page >= totalPages}
              onClick={() => setPage(page + 1)}
            >
              Next
            </Button>
          </div>
        </div>
      )}

      {showSessionDialog && <SessionDialog
        open={showSessionDialog}
        onOpenChange={(open) => {
          if (!open) {
            setShowSessionDialog(false);
            setStartOnSave(false);
            setEditingSession(null);
          }
        }}
        session={editingSession}
        sectionId={sectionId ?? (editingSession ? sessionSections[editingSession.id]?.id : undefined)}
        sectionName={sectionName ?? (editingSession ? sessionSections[editingSession.id]?.name : undefined)}
        startOnSave={startOnSave}
        onSave={handleSave}
      />}

      <SessionConfirmDialog
        open={showConfirmDialog}
        onOpenChange={(open) => setShowConfirmDialog(open)}
        session={confirmingSession}
        action={confirmAction}
        onConfirm={handleConfirmAction}
      />

    </div>
  );
}
