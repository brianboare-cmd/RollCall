import { useState, useMemo, useCallback, useEffect } from "react";
import { Button, Input, Select } from "@fluentui/react-components";
import { SearchRegular } from "@fluentui/react-icons";
import SessionTable from "./components/SessionTable";
import SessionDialog from "./components/SessionDialog";
import SessionConfirmDialog from "./components/SessionConfirmDialog";
import ActiveSessionView from "./ActiveSessionView";
import { Session } from "./lib/sessionModel";
import {
  listSessions,
  createSession,
  updateSession,
  deleteSession,
  changeSessionStatus,
} from "./lib/sessionService";
import "./Sessions.css";

export default function SessionsView() {
  const [sessions, setSessions] = useState<Session[]>([]);
  const [searchQuery, setSearchQuery] = useState("");
  const [filterStatus, setFilterStatus] = useState("all");
  const [showSessionDialog, setShowSessionDialog] = useState(false);
  const [showConfirmDialog, setShowConfirmDialog] = useState(false);
  const [editingSession, setEditingSession] = useState<Session | null>(null);
  const [confirmingSession, setConfirmingSession] = useState<Session | null>(null);
  const [confirmAction, setConfirmAction] = useState<"complete" | "cancel">(
    "complete"
  );
  const [activeSessionId, setActiveSessionId] = useState<string | null>(null);
  const [page, setPage] = useState(1);
  const pageSize = 10;
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    loadSessions();
  }, []);

  const loadSessions = useCallback(async () => {
    try {
      setLoading(true);
      setError(null);
      const data = await listSessions();
      setSessions(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to load sessions");
    } finally {
      setLoading(false);
    }
  }, []);

  const filteredSessions = useMemo(() => {
    return sessions.filter((s) => {
      const matchesSearch =
        s.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
        s.id.toLowerCase().includes(searchQuery.toLowerCase()) ||
        s.location.toLowerCase().includes(searchQuery.toLowerCase());

      const matchesFilter =
        filterStatus === "all" || s.status === filterStatus;

      return matchesSearch && matchesFilter;
    });
  }, [sessions, searchQuery, filterStatus]);

  const totalPages = Math.max(1, Math.ceil(filteredSessions.length / pageSize));
  const currentPageSessions = useMemo(() => {
    const start = (page - 1) * pageSize;
    return filteredSessions.slice(start, start + pageSize);
  }, [filteredSessions, page, pageSize]);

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
    setConfirmAction("cancel");
    setShowConfirmDialog(true);
  }, []);

  const handleStart = useCallback(async (session: Session) => {
    try {
      await changeSessionStatus(session.id, "In Progress");
      await loadSessions();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to start session");
    }
  }, []);

  const handlePause = useCallback(async (session: Session) => {
    try {
      await changeSessionStatus(session.id, "Paused");
      await loadSessions();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to pause session");
    }
  }, []);

  const handleResume = useCallback(async (session: Session) => {
    try {
      await changeSessionStatus(session.id, "In Progress");
      await loadSessions();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Failed to resume session");
    }
  }, []);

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

  const handleViewQr = useCallback((session: Session) => {
    setActiveSessionId(session.id);
  }, []);

  const handleCloseActiveSession = useCallback(() => {
    setActiveSessionId(null);
  }, []);

  const handleSave = useCallback(
    async (session: Session) => {
      if (editingSession) {
        try {
          const updated = await updateSession(session);
          setSessions((prev) =>
            prev.map((s) => (s.id === updated.id ? updated : s))
          );
          setShowSessionDialog(false);
          setEditingSession(null);
          setPage(1);
        } catch (err) {
          setError(err instanceof Error ? err.message : "Failed to update session");
        }
      } else {
        try {
          const created = await createSession(session);
          setSessions((prev) => [...prev, created]);
          setShowSessionDialog(false);
          setPage(1);
        } catch (err) {
          setError(err instanceof Error ? err.message : "Failed to create session");
        }
      }
    },
    [editingSession]
  );

  const handleConfirmAction = useCallback(async () => {
    if (confirmingSession) {
      try {
        if (confirmAction === "complete") {
          await changeSessionStatus(confirmingSession.id, "Completed");
        } else if (confirmAction === "cancel") {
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
  }, [confirmingSession, confirmAction]);

  return (
    <div className="view sessions sessions-page">
      <div className="view-header">
        <h1 className="view-heading">Sessions</h1>
        <p className="view-subtitle">Create and manage attendance sessions.</p>
      </div>

      {error && (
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
      )}

      <div className="session-toolbar">
        <div className="session-search">
          <div className="search-wrapper">
            <SearchRegular className="search-icon" />
            <Input
              value={searchQuery}
              onChange={(_ev, data) => setSearchQuery(data.value ?? "")}
              placeholder="Search by name, ID or email"
              appearance="outline"
            />
          </div>
          <div className="session-filter">
            <Select
              value={filterStatus}
              onChange={(_ev, data) => setFilterStatus(data.value ?? "all")}
              appearance="outline"
            >
              <option value="all">All sessions</option>
              <option value="Scheduled">Scheduled</option>
              <option value="In Progress">In Progress</option>
              <option value="Paused">Paused</option>
              <option value="Completed">Completed</option>
              <option value="Cancelled">Cancelled</option>
            </Select>
          </div>
        </div>
        <Button
          className="add-session-button"
          icon={<span style={{ fontSize: 16 }}>+</span>}
          appearance="primary"
          onClick={handleAdd}
          disabled={loading}
        >
          New Session
        </Button>
      </div>

      <SessionTable
        sessions={currentPageSessions}
        onEdit={handleEdit}
        onDelete={handleDelete}
        onStart={handleStart}
        onPause={handlePause}
        onResume={handleResume}
        onComplete={handleComplete}
        onCancel={handleCancel}
        onViewQr={handleViewQr}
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

      <SessionDialog
        open={showSessionDialog}
        onOpenChange={(open) => {
          if (!open) {
            setShowSessionDialog(false);
            setEditingSession(null);
          }
        }}
        session={editingSession}
        onSave={handleSave}
      />

      <SessionConfirmDialog
        open={showConfirmDialog}
        onOpenChange={(open) => setShowConfirmDialog(open)}
        session={confirmingSession}
        action={confirmAction}
        onConfirm={handleConfirmAction}
      />

      {activeSessionId && (
        <ActiveSessionView
          sessionId={activeSessionId}
          onClose={handleCloseActiveSession}
        />
      )}
    </div>
  );
}
