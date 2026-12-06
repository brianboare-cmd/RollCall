import { useEffect, useState } from "react";
import {
  Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle,
  Field, ProgressBar, Select, Spinner,
} from "@fluentui/react-components";
import {
  AddRegular, ArrowRightRegular, CalendarRegular, ChartMultipleRegular, MoreHorizontalRegular,
} from "@fluentui/react-icons";
import { useDesktopLocation } from "../../lib/desktopLocation";
import { countSectionAttendees, type Section } from "../sections/sectionService";
import { getSessionAttendanceStats, type SessionAttendanceStats } from "../sessions/lib/attendanceService";
import type { Session } from "../sessions/lib/sessionModel";
import { listSectionSessions } from "../sessions/lib/sessionService";
import { formatSessionDate, newestSessionsFirst } from "../sessions/lib/sessionList";
import "./Dashboard.css";

interface DashboardProps {
  sections: Section[];
  onNew: () => void;
  onSelectSessions: () => void;
  onSelectReports: () => void;
  onOpen: (id: string, sessionId?: string, tab?: "new-session") => void;
}

type ScopedSession = { session: Session; section: Section };
type SessionWithStats = ScopedSession & { stats: SessionAttendanceStats | null };
type DashboardData = { live?: ScopedSession; completed: SessionWithStats[]; recent: SessionWithStats[]; hasMore: boolean };

const dateFormat = new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric" });
const numberFormat = new Intl.NumberFormat();

function sessionDate({ date, startTime }: Session) {
  return new Date(date + "T" + startTime);
}

function formatDate(date: Date) {
  return Number.isNaN(date.getTime()) ? "" : dateFormat.format(date);
}

async function loadDashboard(sections: Section[], liveId?: string): Promise<DashboardData> {
  const sessions = (await listSectionSessions(sections)).sort((a, b) => newestSessionsFirst(a.session, b.session));
  const live = sessions.find(({ session }) => session.id === liveId);
  const completed = sessions.filter(({ session }) => session.status === "Completed").slice(0, 6);
  const now = Date.now();
  const upcoming = ({ session }: ScopedSession) => session.status === "Scheduled" && sessionDate(session).getTime() > now;
  const recent = [...sessions.filter((entry) => !upcoming(entry)), ...sessions.filter(upcoming).reverse()].slice(0, 3);
  const stats = new Map(await Promise.all([...new Set([...completed, ...recent].map(({ session }) => session.id))].map(async (id) =>
    [id, await getSessionAttendanceStats(id).catch(() => null)] as const
  )));
  const withStats = (item: ScopedSession): SessionWithStats => ({ ...item, stats: stats.get(item.session.id) ?? null });
  return { live, completed: completed.map(withStats), recent: recent.map(withStats), hasMore: sessions.length > recent.length };
}

export default function DashboardView({ sections, onNew, onSelectSessions, onSelectReports, onOpen }: DashboardProps) {
  const [load, setLoad] = useState<{ sections: Section[]; data: DashboardData | null }>();
  const [retry, setRetry] = useState(0);
  const [attendeeTotal, setAttendeeTotal] = useState<{ sections: Section[]; count: number | null }>();
  const [liveStats, setLiveStats] = useState<{ id: string; stats: SessionAttendanceStats | null }>();
  const [choosingSection, setChoosingSection] = useState(false);
  const [sectionId, setSectionId] = useState("");
  const [showLocationStatus, setShowLocationStatus] = useState(false);
  const { state: location, refresh: refreshLocation } = useDesktopLocation();
  const activeSections = sections.filter((section) => section.active_session_id);
  const active = activeSections.find((section) => section.active_session_status === "In Progress") ?? activeSections[0];
  const liveId = active?.active_session_id ?? undefined;
  const stats = liveId && liveStats?.id === liveId ? liveStats.stats : null;

  function addSession() {
    if (sections.length === 0) {
      onNew();
    } else if (sections.length === 1) {
      onOpen(sections[0].id, undefined, "new-session");
    } else {
      setSectionId("");
      setChoosingSection(true);
    }
  }

  const locationStatus = location.status === "ready"
    ? `Location updated. Estimated accuracy ${Math.ceil(location.fix.accuracy_meters)} m.`
    : location.status === "unavailable" ? location.reason : "Refreshing location…";

  useEffect(() => {
    let cancelled = false;
    countSectionAttendees().then(
      (count) => { if (!cancelled) setAttendeeTotal({ sections, count }); },
      () => { if (!cancelled) setAttendeeTotal({ sections, count: null }); },
    );
    loadDashboard(sections, liveId).then(
      (data) => { if (!cancelled) setLoad({ sections, data }); },
      () => { if (!cancelled) setLoad({ sections, data: null }); },
    );
    return () => { cancelled = true; };
  }, [sections, liveId, retry]);

  useEffect(() => {
    if (!liveId) return;
    let cancelled = false;
    let timer: number;
    async function refresh(id: string) {
      const stats = await getSessionAttendanceStats(id).catch(() => null);
      if (cancelled) return;
      setLiveStats({ id, stats });
      timer = window.setTimeout(() => { void refresh(id); }, 5000);
    }
    void refresh(liveId);
    return () => { cancelled = true; window.clearTimeout(timer); };
  }, [liveId]);

  const data = load?.sections === sections ? load.data : undefined;
  const liveSession = data?.live?.session;
  const plannedHeadcount = liveSession && liveSession.id === liveId ? liveSession.expectedAttendees : null;
  const recent = data?.recent ?? [];
  const attendance = data?.completed ?? [];
  const totalEligible = attendance.reduce((sum, row) => sum + (row.stats?.expected ?? 0), 0);
  const totalPresent = attendance.reduce((sum, row) => sum + (row.stats?.present ?? 0), 0);
  const completeStats = attendance.every((row) => row.stats !== null);
  const attendanceRate = totalEligible && completeStats ? Math.round(totalPresent / totalEligible * 100) + "%" : "\u2014";
  const uniqueAttendees = attendeeTotal?.sections === sections ? attendeeTotal.count : undefined;
  const latest = attendance[0];
  const chart = [...attendance].reverse();

  return (
    <div className="dashboard-workspace">
      <header className="dashboard-header">
        <h1>Dashboard</h1>
        <Button appearance="outline" icon={<AddRegular />} onClick={onNew}>New section</Button>
      </header>

      {(data === null || uniqueAttendees === null) && <div className="dashboard-load-error" role="status">
        Some dashboard totals could not be loaded. <Button size="small" onClick={() => { setLoad(undefined); setAttendeeTotal(undefined); setRetry((value) => value + 1); }}>Try again</Button>
      </div>}

      <div className="dashboard-layout">
        <section className="dashboard-card dashboard-insights" aria-labelledby="dashboard-attendance-title">
          <dl className="dashboard-metrics" aria-label="Attendance summary">
            <div><dt>Total attendees</dt><dd>{uniqueAttendees == null ? "\u2014" : numberFormat.format(uniqueAttendees)}</dd><span>Across section rosters</span></div>
            <div><dt>Sections</dt><dd>{numberFormat.format(sections.length)}</dd><span>{activeSections.length} with an open session</span></div>
            <div><dt>Recent attendance</dt><dd>{attendanceRate}</dd><span>{attendance.length ? "Last " + attendance.length + (attendance.length === 1 ? " session" : " sessions") : "Completed sessions"}</span></div>
          </dl>
          <header className="dashboard-card-heading dashboard-chart-heading">
            <div><h2 id="dashboard-attendance-title">Attendance trend</h2><p>Share of eligible attendees checked in</p></div>
            <Button size="small" appearance="subtle" icon={<ArrowRightRegular />} iconPosition="after" onClick={onSelectReports}>Reports</Button>
          </header>
          <div className="dashboard-chart">
            <div className="dashboard-chart-axis" aria-hidden="true"><span>100%</span><span>75%</span><span>50%</span><span>25%</span><span>0%</span></div>
            <div className="dashboard-chart-grid">
              {chart.length > 0 ? <ul className="dashboard-chart-columns" aria-label="Most recent completed sessions, oldest to newest">
                {chart.map(({ session, section, stats }) => {
                  const percent = stats?.expected ? Math.min(100, Math.max(0, Math.round(stats.present / stats.expected * 100))) : null;
                  const detail = section.name + " \u00b7 " + session.name + " \u00b7 " + (percent === null ? (stats ? "No eligible attendees" : "Unavailable") : stats?.present + " of " + stats?.expected + " checked in");
                  return <li className="dashboard-chart-column" key={session.id} data-latest={session.id === latest?.session.id} title={detail}>
                    <div className="dashboard-chart-track">
                      {percent !== null && <span className="dashboard-chart-bar" style={{ height: percent + "%" }} />}
                      <span className="dashboard-chart-value" style={{ bottom: percent === null ? "6px" : "clamp(5px, calc(" + percent + "% + 6px), calc(100% - 23px))" }}>
                        {percent === null ? "\u2014" : percent + "%"}
                      </span>
                    </div>
                    <span className="dashboard-chart-date">{formatDate(sessionDate(session))}</span>
                    <span className="dashboard-sr-only">{detail}</span>
                  </li>;
                })}
              </ul> : <div className="dashboard-chart-empty" role="status">
                {data === undefined ? <Spinner size="tiny" label="Loading attendance" /> : <>
                  <span className="dashboard-action-icon"><ChartMultipleRegular /></span>
                  <strong>{data === null ? "Attendance unavailable" : "No completed sessions yet"}</strong>
                  <span>{data === null ? "Try loading the dashboard again." : "Finish a session to see attendance here."}</span>
                </>}
              </div>}
            </div>
          </div>
        </section>

        <section className="dashboard-card dashboard-actions" aria-labelledby="dashboard-actions-title">
          <header className="dashboard-card-heading"><h2 id="dashboard-actions-title">Session workspace</h2></header>
          <ul className="dashboard-action-list">
            <li><Button className="dashboard-action-button" appearance="outline" onClick={addSession}>Add Session</Button></li>
            <li><Button className="dashboard-action-button" appearance="outline" onClick={onSelectReports}>View Report</Button></li>
            <li><Button className="dashboard-action-button" appearance="outline" disabledFocusable={location.status === "locating"}
              onClick={() => { setShowLocationStatus(true); void refreshLocation().catch(() => {}); }}>Refresh Location</Button></li>
          </ul>
          {showLocationStatus && <p className="dashboard-location-status" role="status">{locationStatus}</p>}
          <Dialog open={choosingSection} onOpenChange={(_, event) => setChoosingSection(event.open)}>
            <DialogSurface>
              <DialogBody>
                <DialogTitle>Choose a section</DialogTitle>
                <DialogContent>
                  <Field label="Section">
                    <Select value={sectionId} onChange={(_, event) => setSectionId(event.value)}>
                      <option value="" disabled>Select a section</option>
                      {sections.map((section) => <option key={section.id} value={section.id}>
                        {section.name}{section.code ? ` (${section.code})` : ""}
                      </option>)}
                    </Select>
                  </Field>
                </DialogContent>
                <DialogActions>
                  <Button onClick={() => setChoosingSection(false)}>Cancel</Button>
                  <Button appearance="primary" disabled={!sections.some((section) => section.id === sectionId)} onClick={() => {
                    setChoosingSection(false);
                    onOpen(sectionId, undefined, "new-session");
                  }}>Continue</Button>
                </DialogActions>
              </DialogBody>
            </DialogSurface>
          </Dialog>
        </section>

        <section className="dashboard-card dashboard-recent" aria-labelledby="dashboard-recent-sessions-title">
          <header className="dashboard-card-heading">
            <h2 id="dashboard-recent-sessions-title">Recent sessions</h2>
          </header>
          {recent.length ? <ul className="dashboard-recent-list">
            {recent.map(({ session, stats: savedStats }) => (
              <li key={session.id}>
                <span className="dashboard-action-icon"><CalendarRegular /></span>
                <span className="dashboard-session-info"><strong>{session.name}</strong>
                  <span>{formatSessionDate(session.date)} · {session.startTime.slice(0, 5)}</span>
                </span>
                <span className="dashboard-session-count">
                  {session.id === liveId && stats ? numberFormat.format(stats.present) : savedStats ? numberFormat.format(savedStats.present) : "—"} checked in
                </span>
              </li>
            ))}
          </ul> : <p className="dashboard-empty" role="status">{data === undefined ? "Loading sessions" : data === null ? "Sessions unavailable" : "No recent sessions yet."}</p>}
          <footer className="dashboard-recent-footer">
            {data?.hasMore && <MoreHorizontalRegular aria-hidden="true" />}
            <Button size="small" appearance="subtle" icon={<ArrowRightRegular />} iconPosition="after" onClick={onSelectSessions}>All sessions</Button>
          </footer>
        </section>

        <section className="dashboard-card dashboard-checkins" aria-labelledby="dashboard-checkins-title">
          <header className="dashboard-card-heading"><h2 id="dashboard-checkins-title">{active ? "Live check-ins" : "Latest results"}</h2></header>
          <div className="dashboard-checkins-content">
            {active ? <>
              {plannedHeadcount != null && <p>Planned headcount <b>{numberFormat.format(plannedHeadcount)}</b></p>}
              {stats ? <>
                <strong>{numberFormat.format(stats.present)} / {numberFormat.format(stats.expected)}</strong><span> eligible attendees checked in</span>
                <ProgressBar aria-label="Session check-ins" value={stats.present} max={Math.max(1, stats.expected)} />
              </> : <span role="status">{liveStats?.id === liveId ? "Count unavailable" : "Loading count"}</span>}
            </> : latest ? <>
              <p>{latest.session.name}</p>
              {latest.stats ? <>
                <strong>{latest.stats.present} / {latest.stats.expected}</strong><span> checked in</span>
                <ProgressBar aria-label="Check-ins in the latest completed session" value={latest.stats.present} max={Math.max(1, latest.stats.expected)} />
              </> : <span>Count unavailable</span>}
            </> : <span>{data === undefined ? "Loading results" : "No results yet."}</span>}
          </div>
        </section>
      </div>
    </div>
  );
}
