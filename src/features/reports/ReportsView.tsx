import { listRoster } from "../sections/sectionService";
import { getSessionAttendees } from "../sessions/lib/sessionService";
/**
 * ReportsView — RollCall Step 14 (Tasks D, E, F)
 *
 * Three-tab attendance reporting UI backed by real Tauri commands:
 *
 * 1. Session Reports (Task D)
 *    - Session selector, date range filter, session status filter
 *    - Session name, start/end times, eligibility/attendee counts
 *    - Attendance percentage, attendee details, check-in timestamps
 *
 * 2. Attendee History (Task E)
 *    - Per-attendee: eligible sessions, attended, missed, attendance %
 *    - Check-in timestamps per session
 *
 * 3. Attendance Overview (Task F)
 *    - Date range selection
 *    - Completed sessions count, total expected/recorded/missed
 *    - Attendance rate, trend chart, session-level comparison
 */

import { useState, useEffect, useCallback, useMemo } from "react";
import { Button, Input, Select, Table, Badge } from "@fluentui/react-components";
import {
  getSessionAttendanceStats,
  getSessionAttendanceRecords,
  getAttendeeAttendanceRecords,
} from "../sessions/lib/attendanceService";
import { listSessions } from "../sessions/lib/sessionService";
import { listAttendees } from "../attendees/lib/attendeeService";
import type { Session } from "../sessions/lib/sessionModel";
import type { Attendee } from "../attendees/lib/attendeeModel";
import type { AttendanceRecord, SessionAttendanceStats } from "../sessions/lib/attendanceModel";

interface SessionReportRow {
  session: Session;
  stats: SessionAttendanceStats;
  records: AttendanceRecord[];
}

interface AttendeeHistoryRow {
  attendee: Attendee;
  eligibleSessions: number;
  attendedSessions: number;
  missedSessions: number;
  attendanceRate: number;
}

interface OverviewStats {
  dateRange: string;
  completedSessions: number;
  totalExpected: number;
  totalRecorded: number;
  totalMissed: number;
  attendanceRate: number;
  sessionsByDate: Array<{ date: string; expected: number; recorded: number }>;
}

type ReportTab = "sessions" | "attendees" | "overview";

const STATUS_OPTIONS: { value: string; label: string }[] = [
  { value: "all", label: "All statuses" },
  { value: "Scheduled", label: "Scheduled" },
  { value: "In Progress", label: "In Progress" },
  { value: "Paused", label: "Paused" },
  { value: "Completed", label: "Completed" },
  { value: "Cancelled", label: "Cancelled" },
];

const formatDate = (iso: string | null): string => {
  if (!iso) return "—";
  return new Date(iso).toLocaleDateString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
  });
};

const formatDateTime = (iso: string | null): string => {
  if (!iso) return "—";
  return new Date(iso).toLocaleString(undefined, {
    year: "numeric",
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
};

const formatRate = (rate: number): string => `${rate.toFixed(1)}%`;

const statusBadge = (status: string): React.ReactNode => {
  const colorMap: Record<string, string> = {
    Scheduled: "neutral",
    "In Progress": "primary",
    Paused: "warning",
    Completed: "success",
    Cancelled: "critical",
  };
  return <Badge appearance={colorMap[status] as any}>{status}</Badge>;
};

export default function ReportsView({ sectionId, sectionName }: { sectionId?: string; sectionName?: string }) {
  const loadPeople = useCallback(async () => sectionId ? (await listRoster(sectionId)).map((item) => item.attendee) : listAttendees(), [sectionId]);
  const [activeTab, setActiveTab] = useState<ReportTab>("sessions");

  // --- Session Reports state (Task D) ---
  const [sessionReports, setSessionReports] = useState<SessionReportRow[]>([]);
  const [sessionLoading, setSessionLoading] = useState(true);
  const [sessionError, setSessionError] = useState<string | null>(null);
  const [sessionFilter, setSessionFilter] = useState("all");
  const [dateFrom, setDateFrom] = useState("");
  const [dateTo, setDateTo] = useState("");
  const [searchQuery, setSearchQuery] = useState("");
  const [expandedSession, setExpandedSession] = useState<string | null>(null);

  // --- Attendee History state (Task E) ---
  const [attendees, setAttendees] = useState<Attendee[]>([]);
  const [attendeeHistory, setAttendeeHistory] = useState<AttendeeHistoryRow[]>([]);
  const [attendeeLoading, setAttendeeLoading] = useState(true);
  const [attendeeError, setAttendeeError] = useState<string | null>(null);
  const [attendeeFilter, setAttendeeFilter] = useState("all");

  // --- Attendance Overview state (Task F) ---
  const [overviewStats, setOverviewStats] = useState<OverviewStats | null>(null);
  const [overviewLoading, setOverviewLoading] = useState(true);
  const [overviewError, setOverviewError] = useState<string | null>(null);
  const [overviewDateFrom, setOverviewDateFrom] = useState("");
  const [overviewDateTo, setOverviewDateTo] = useState("");

  // ============================================================================
  // Session Reports (Task D)
  // ============================================================================

  const loadSessionReports = useCallback(async () => {
    try {
      setSessionLoading(true);
      setSessionError(null);
      const [sessionList, attendeeList] = await Promise.all([
        listSessions(sectionId),
        loadPeople(),
      ]);
      setAttendees(attendeeList);

      const reportRows: SessionReportRow[] = [];
      for (const session of sessionList) {
        const [stats, records] = await Promise.all([
          getSessionAttendanceStats(session.id),
          getSessionAttendanceRecords(session.id),
        ]);
        reportRows.push({ session, stats, records });
      }
      setSessionReports(reportRows);
    } catch (err) {
      setSessionError(err instanceof Error ? err.message : "Failed to load session reports");
    } finally {
      setSessionLoading(false);
    }
  }, [sectionId, loadPeople]);

  useEffect(() => {
    loadSessionReports();
  }, [loadSessionReports]);

  const filteredSessionReports = useMemo(() => {
    return sessionReports.filter(({ session }) => {
      const matchesSearch =
        session.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
        session.id.toLowerCase().includes(searchQuery.toLowerCase());
      const matchesStatus = sessionFilter === "all" || session.status === sessionFilter;

      let matchesDate = true;
      if (dateFrom || dateTo) {
        const sessionDate = new Date(session.date);
        if (dateFrom) {
          const from = new Date(dateFrom);
          from.setHours(0, 0, 0, 0);
          if (sessionDate < from) matchesDate = false;
        }
        if (dateTo) {
          const to = new Date(dateTo);
          to.setHours(23, 59, 59, 999);
          if (sessionDate > to) matchesDate = false;
        }
      }

      return matchesSearch && matchesStatus && matchesDate;
    });
  }, [sessionReports, sessionFilter, dateFrom, dateTo, searchQuery]);

  // ============================================================================
  // Attendee History (Task E)
  // ============================================================================

  const loadAttendeeHistory = useCallback(async () => {
    try {
      setAttendeeLoading(true);
      setAttendeeError(null);
      const [attendeeList, sessionList] = await Promise.all([
        loadPeople(),
        listSessions(sectionId),
      ]);
      setAttendees(attendeeList);

      const finished = await Promise.all(sessionList.filter((session) => session.status === "Completed").map(async (session) => ({
        id: session.id, eligible: await getSessionAttendees(session.id),
      })));
      const history: AttendeeHistoryRow[] = [];
      for (const attendee of attendeeList) {
        const records = await getAttendeeAttendanceRecords(attendee.id);

        const eligibleSessions = finished.filter((session) => session.eligible.some((person) => person.id === attendee.id));
        const attendedSessions = records.filter((record) => eligibleSessions.some((session) => session.id === record.sessionId)).length;
        const missedSessions = Math.max(0, eligibleSessions.length - attendedSessions);
        const attendanceRate =
          eligibleSessions.length > 0
            ? (attendedSessions / eligibleSessions.length) * 100
            : 0;

        history.push({
          attendee,
          eligibleSessions: eligibleSessions.length,
          attendedSessions,
          missedSessions,
          attendanceRate,
        });
      }
      setAttendeeHistory(history);
    } catch (err) {
      setAttendeeError(err instanceof Error ? err.message : "Failed to load attendee history");
    } finally {
      setAttendeeLoading(false);
    }
  }, [sectionId, loadPeople]);

  useEffect(() => {
    loadAttendeeHistory();
  }, [loadAttendeeHistory]);

  const filteredAttendeeHistory = useMemo(() => {
    return attendeeHistory.filter(({ attendee, attendanceRate }) => {
      const matchesSearch =
        attendee.fullName.toLowerCase().includes(searchQuery.toLowerCase()) ||
        attendee.attendeeCode.toLowerCase().includes(searchQuery.toLowerCase());

      let matchesFilter = true;
      if (attendeeFilter === "perfect") {
        matchesFilter = attendanceRate >= 100;
      } else if (attendeeFilter === "partial") {
        matchesFilter = attendanceRate > 0 && attendanceRate < 100;
      } else if (attendeeFilter === "none") {
        matchesFilter = attendanceRate === 0;
      }

      return matchesSearch && matchesFilter;
    });
  }, [attendeeHistory, attendeeFilter, searchQuery]);

  // ============================================================================
  // Attendance Overview (Task F)
  // ============================================================================

  const loadOverviewStats = useCallback(async () => {
    try {
      setOverviewLoading(true);
      setOverviewError(null);
      const sessionList = await listSessions(sectionId);

      const completed = sessionList.filter((s: Session) => s.status === "Completed");

      let totalExpected = 0;
      let totalRecorded = 0;
      let totalMissed = 0;
      const sessionsByDate: Array<{ date: string; expected: number; recorded: number }> = [];

      for (const session of completed) {
        const inDateRange =
          (!overviewDateFrom || new Date(session.date) >= new Date(overviewDateFrom)) &&
          (!overviewDateTo || new Date(session.date) <= new Date(overviewDateTo));
        if (!inDateRange) continue;

        const stats = await getSessionAttendanceStats(session.id);
        totalExpected += stats.expected;
        totalRecorded += stats.present;
        totalMissed += stats.absent;

        sessionsByDate.push({
          date: session.date,
          expected: stats.expected,
          recorded: stats.present,
        });
      }

      const attendanceRate =
        totalExpected > 0 ? (totalRecorded / totalExpected) * 100 : 0;

      setOverviewStats({
        dateRange: `${overviewDateFrom || "start"} — ${overviewDateTo || "present"}`,
        completedSessions: sessionsByDate.length,
        totalExpected,
        totalRecorded,
        totalMissed,
        attendanceRate,
        sessionsByDate: sessionsByDate.sort((a, b) => a.date.localeCompare(b.date)),
      });
    } catch (err) {
      setOverviewError(err instanceof Error ? err.message : "Failed to load overview stats");
    } finally {
      setOverviewLoading(false);
    }
  }, [overviewDateFrom, overviewDateTo, sectionId]);

  useEffect(() => {
    loadOverviewStats();
  }, [loadOverviewStats]);

  // ============================================================================
  // Render helpers
  // ============================================================================

  const renderSessionReportsTable = () => {
    if (sessionLoading) return <div className="muted">Loading session reports…</div>;
    if (sessionError) {
      return (
        <div style={{ backgroundColor: "var(--rc-status-error-surface)", color: "var(--rc-status-error)", padding: "12px 24px", border: "1px solid var(--rc-status-error-border)", borderRadius: "4px" }}>
          {sessionError}
        </div>
      );
    }
    if (filteredSessionReports.length === 0) {
      return <div className="muted">No sessions match the current filters.</div>;
    }

    return (
      <Table>
        <thead>
          <tr>
            <th>Session</th>
            <th>Date</th>
            <th>Time</th>
            <th>Status</th>
            <th>Eligible</th>
            <th>Present</th>
            <th>Absent</th>
            <th>Rate</th>
            <th>Actions</th>
          </tr>
        </thead>
        <tbody>
          {filteredSessionReports.map(({ session, stats, records }) => {
            const isExpanded = expandedSession === session.id;
            return (
              <>
                <tr key={session.id}>
                  <td>{session.name}</td>
                  <td>{formatDate(session.date)}</td>
                  <td>{session.startTime} - {session.endTime ?? "—"}</td>
                  <td>{statusBadge(session.status)}</td>
                  <td>{stats.expected}</td>
                  <td>{stats.present}</td>
                  <td>{stats.absent}</td>
                  <td>{formatRate(stats.rate)}</td>
                  <td>
                    <Button appearance="subtle" size="small" onClick={() => setExpandedSession(isExpanded ? null : session.id)}>
                      {isExpanded ? "Collapse" : "Details"}
                    </Button>
                  </td>
                </tr>
                {isExpanded && (
                  <tr key={`${session.id}-detail`}>
                    <td colSpan={9}>
                      <div style={{ padding: "12px 24px", background: "var(--rc-surface-surface)", borderTop: "1px solid var(--rc-border)" }}>
                        <div style={{ fontWeight: 600, marginBottom: 8 }}>Attendee Details</div>
                        {records.length === 0 ? (
                          <div className="muted">No check-ins recorded.</div>
                        ) : (
                          <Table size="small">
                            <thead>
                              <tr><th>Attendee</th><th>Check-in Time</th></tr>
                            </thead>
                            <tbody>
                              {records.map((r) => {
                                const attendee = attendees.find((a) => a.id === r.attendeeId);
                                return (
                                  <tr key={r.id}>
                                    <td>
                                      {attendee?.fullName ?? r.attendeeId}
                                      {attendee?.attendeeCode && (
                                        <span style={{ fontSize: 12, color: "var(--rc-text-secondary)", marginLeft: 6 }}>( {attendee.attendeeCode} )</span>
                                      )}
                                    </td>
                                    <td>{formatDateTime(r.checkedInAt)}</td>
                                  </tr>
                                );
                              })}
                            </tbody>
                          </Table>
                        )}
                        <div style={{ marginTop: 8, fontWeight: 600 }}>Not Checked In</div>
                        <div style={{ marginTop: 4 }}>
                          {`${stats.expected - stats.present} of ${stats.expected} eligible`}
                        </div>
                      </div>
                    </td>
                  </tr>
                )}
              </>
            );
          })}
        </tbody>
      </Table>
    );
  };

  const renderAttendeeHistoryTable = () => {
    if (attendeeLoading) return <div className="muted">Loading attendee history…</div>;
    if (attendeeError) {
      return (
        <div style={{ backgroundColor: "var(--rc-status-error-surface)", color: "var(--rc-status-error)", padding: "12px 24px", border: "1px solid var(--rc-status-error-border)", borderRadius: "4px" }}>
          {attendeeError}
        </div>
      );
    }
    if (filteredAttendeeHistory.length === 0) {
      return <div className="muted">No attendees match the current filters.</div>;
    }

    return (
      <Table>
        <thead>
          <tr>
            <th>Attendee</th>
            <th>Code</th>
            <th>Eligible</th>
            <th>Attended</th>
            <th>Missed</th>
            <th>Rate</th>
          </tr>
        </thead>
        <tbody>
          {filteredAttendeeHistory.map((row) => (
            <tr key={row.attendee.id}>
              <td>{row.attendee.fullName}</td>
              <td>{row.attendee.attendeeCode}</td>
              <td>{row.eligibleSessions}</td>
              <td>{row.attendedSessions}</td>
              <td>{row.missedSessions}</td>
              <td>{formatRate(row.attendanceRate)}</td>
            </tr>
          ))}
        </tbody>
      </Table>
    );
  };

  const renderOverviewStats = () => {
    if (overviewLoading) return <div className="muted">Loading overview statistics…</div>;
    if (overviewError) {
      return (
        <div style={{ backgroundColor: "var(--rc-status-error-surface)", color: "var(--rc-status-error)", padding: "12px 24px", border: "1px solid var(--rc-status-error-border)", borderRadius: "4px" }}>
          {overviewError}
        </div>
      );
    }
    if (!overviewStats) return <div className="muted">No data available.</div>;

    const { totalExpected, totalRecorded, totalMissed, attendanceRate } = overviewStats;

    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 16 }}>
        <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(200px, 1fr))", gap: 12 }}>
          <div style={{ padding: "16px 20px", background: "var(--rc-surface-surface)", border: "1px solid var(--rc-border)", borderRadius: "4px" }}>
            <div style={{ fontSize: 12, color: "var(--rc-text-secondary)", marginBottom: 6, fontWeight: 600 }}>Completed Sessions</div>
            <div style={{ fontSize: 24, fontWeight: 600 }}>{overviewStats.completedSessions}</div>
          </div>
          <div style={{ padding: "16px 20px", background: "var(--rc-surface-surface)", border: "1px solid var(--rc-border)", borderRadius: "4px" }}>
            <div style={{ fontSize: 12, color: "var(--rc-text-secondary)", marginBottom: 6, fontWeight: 600 }}>Expected Attendance</div>
            <div style={{ fontSize: 24, fontWeight: 600 }}>{totalExpected}</div>
          </div>
          <div style={{ padding: "16px 20px", background: "var(--rc-surface-surface)", border: "1px solid var(--rc-border)", borderRadius: "4px" }}>
            <div style={{ fontSize: 12, color: "var(--rc-text-secondary)", marginBottom: 6, fontWeight: 600 }}>Recorded Check-ins</div>
            <div style={{ fontSize: 24, fontWeight: 600, color: "var(--rc-status-success)" }}>{totalRecorded}</div>
          </div>
          <div style={{ padding: "16px 20px", background: "var(--rc-surface-surface)", border: "1px solid var(--rc-border)", borderRadius: "4px" }}>
            <div style={{ fontSize: 12, color: "var(--rc-text-secondary)", marginBottom: 6, fontWeight: 600 }}>Missed</div>
            <div style={{ fontSize: 24, fontWeight: 600, color: "var(--rc-status-error)" }}>{totalMissed}</div>
          </div>
          <div style={{ padding: "16px 20px", background: "var(--rc-surface-rail-active)", border: "1px solid var(--rc-accent)", borderRadius: "4px" }}>
            <div style={{ fontSize: 12, color: "var(--rc-text-secondary)", marginBottom: 6, fontWeight: 600 }}>Attendance Rate</div>
            <div style={{ fontSize: 32, fontWeight: 700, color: "var(--rc-accent)" }}>{formatRate(attendanceRate)}</div>
          </div>
        </div>

        <div style={{ padding: "16px 20px", background: "var(--rc-surface-surface)", border: "1px solid var(--rc-border)", borderRadius: "4px" }}>
          <div style={{ fontWeight: 600, marginBottom: 12 }}>Session-Level Comparison</div>
          {overviewStats.sessionsByDate.length === 0 ? (
            <div className="muted">No completed sessions in the selected date range.</div>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              {overviewStats.sessionsByDate.map((entry) => {
                const rate = entry.expected > 0 ? (entry.recorded / entry.expected) * 100 : 0;
                const barWidth = Math.min(100, rate);
                return (
                  <div key={entry.date} style={{ display: "flex", gap: 12, alignItems: "center" }}>
                    <span style={{ width: 120, fontSize: 12, color: "var(--rc-text-secondary)" }}>
                      {new Date(entry.date).toLocaleDateString(undefined, { month: "short", day: "numeric" })}
                    </span>
                    <div style={{ flex: 1, height: 20, background: "var(--rc-border)", borderRadius: "2px", overflow: "hidden" }}>
                      <div style={{ height: "100%", width: `${barWidth}%`, background: rate >= 90 ? "var(--rc-status-success)" : rate >= 70 ? "var(--rc-accent)" : "var(--rc-status-warning)", borderRadius: "2px" }} />
                    </div>
                    <span style={{ width: 40, fontSize: 12, fontWeight: 600, color: "var(--rc-text-primary)" }}>{formatRate(rate)}</span>
                  </div>
                );
              })}
            </div>
          )}
        </div>
      </div>
    );
  };

  // ============================================================================
  // Render
  // ============================================================================

  return (
    <div className="view reports">
      <div className="view-header">
        <h1 className="view-heading">Reports</h1>
        <p className="view-subtitle">{sectionName ?? "Attendance reports, attendee history, and session analytics."}</p>
      </div>

      <div style={{ display: "flex", gap: 8, marginBottom: 20, borderBottom: "1px solid var(--rc-border)", paddingBottom: 12 }}>
        {[
          { id: "sessions" as ReportTab, label: "Session Reports" },
          { id: "attendees" as ReportTab, label: "Attendee History" },
          { id: "overview" as ReportTab, label: "Attendance Overview" },
        ].map((item) => (
          <Button
            key={item.id}
            appearance={activeTab === item.id ? "primary" : "subtle"}
            size="small"
            onClick={() => setActiveTab(item.id)}
            style={{ borderRadius: "4px" }}
          >
            {item.label}
          </Button>
        ))}
      </div>

      {activeTab === "sessions" && (
        <div style={{ marginTop: 12 }}>
          <div style={{ display: "flex", gap: 12, alignItems: "center", marginBottom: 16, flexWrap: "wrap" }}>
            <Input
              value={searchQuery}
              onChange={(_ev, data) => setSearchQuery(data.value ?? "")}
              placeholder="Search sessions…"
              appearance="outline"
            />
            <Select
              value={sessionFilter}
              onChange={(_ev, data) => setSessionFilter(data.value ?? "all")}
              appearance="outline"
            >
              {STATUS_OPTIONS.map((o) => (
                <option key={o.value} value={o.value}>{o.label}</option>
              ))}
            </Select>
            <input type="date" value={dateFrom} onChange={(e) => setDateFrom(e.currentTarget.value)} style={{ padding: "6px 10px", border: "1px solid var(--rc-border)", borderRadius: "4px", background: "var(--rc-surface-card)" }} />
            <input type="date" value={dateTo} onChange={(e) => setDateTo(e.currentTarget.value)} style={{ padding: "6px 10px", border: "1px solid var(--rc-border)", borderRadius: "4px", background: "var(--rc-surface-card)" }} />
            <Button appearance="outline" onClick={() => { setSearchQuery(""); setSessionFilter("all"); setDateFrom(""); setDateTo(""); }}>Clear filters</Button>
          </div>
          {renderSessionReportsTable()}
        </div>
      )}

      {activeTab === "attendees" && (
        <div style={{ marginTop: 12 }}>
          <div style={{ display: "flex", gap: 12, alignItems: "center", marginBottom: 16, flexWrap: "wrap" }}>
            <Input
              value={searchQuery}
              onChange={(_ev, data) => setSearchQuery(data.value ?? "")}
              placeholder="Search attendees…"
              appearance="outline"
            />
            <Select
              value={attendeeFilter}
              onChange={(_ev, data) => setAttendeeFilter(data.value ?? "all")}
              appearance="outline"
            >
              <option value="all">All attendance rates</option>
              <option value="perfect">100% (perfect)</option>
              <option value="partial">Partial (1-99%)</option>
              <option value="none">0% (never attended)</option>
            </Select>
            <Button appearance="outline" onClick={() => { setSearchQuery(""); setAttendeeFilter("all"); }}>Clear filters</Button>
          </div>
          {renderAttendeeHistoryTable()}
        </div>
      )}

      {activeTab === "overview" && (
        <div style={{ marginTop: 12 }}>
          <div style={{ display: "flex", gap: 12, alignItems: "center", marginBottom: 16, flexWrap: "wrap" }}>
            <input type="date" value={overviewDateFrom} onChange={(e) => setOverviewDateFrom(e.currentTarget.value)} style={{ padding: "6px 10px", border: "1px solid var(--rc-border)", borderRadius: "4px", background: "var(--rc-surface-card)" }} />
            <input type="date" value={overviewDateTo} onChange={(e) => setOverviewDateTo(e.currentTarget.value)} style={{ padding: "6px 10px", border: "1px solid var(--rc-border)", borderRadius: "4px", background: "var(--rc-surface-card)" }} />
            <Button appearance="outline" onClick={() => { setOverviewDateFrom(""); setOverviewDateTo(""); }}>Clear range</Button>
          </div>
          {renderOverviewStats()}
        </div>
      )}
    </div>
  );
}
