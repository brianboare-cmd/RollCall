import { useCallback, useEffect, useState } from "react";
import { Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Field, Input, Menu, MenuItem, MenuList, MenuPopover, MenuTrigger, Select } from "@fluentui/react-components";
import { AddRegular, ArrowLeftRegular, DocumentRegular, MoreHorizontalRegular, SearchRegular } from "@fluentui/react-icons";
import AttendeeProfile from "./AttendeeProfile";
import AttendeeDialog from "../attendees/components/AttendeeDialog";
import CsvImportDialog from "../attendees/components/CsvImportDialog";
import DeviceDialog from "../attendees/components/DeviceDialog";
import { listAttendees, updateAttendee } from "../attendees/lib/attendeeService";
import type { Attendee } from "../attendees/lib/attendeeModel";
import SessionsView from "../sessions/SessionsView";
import { addExistingAttendee, listRoster, registerAttendee, removeSectionAttendee, type RosterEntry, type Section } from "./sectionService";

export type SectionEntry = "sessions" | "new-session" | "first-session" | "attendees";

interface Props {
  section: Section;
  liveId?: string;
  entryTab: SectionEntry;
  onBack: () => void;
  onRosterChange: () => void;
}

export default function SectionWorkspace({ section, liveId, entryTab, onBack, onRosterChange }: Props) {
  const [showAttendees, setShowAttendees] = useState(entryTab === "attendees");
  const [sessionEntry, setSessionEntry] = useState(entryTab === "attendees" ? "sessions" : entryTab);
  const [resumeId, setResumeId] = useState(liveId);
  const [roster, setRoster] = useState<RosterEntry[] | null>(null);
  const [query, setQuery] = useState("");
  const [status, setStatus] = useState("all");
  const [descending, setDescending] = useState(false);
  const [profileId, setProfileId] = useState<string>();
  const [edit, setEdit] = useState<Attendee | null>();
  const [openImport, setOpenImport] = useState(false);
  const [device, setDevice] = useState<Attendee | null>(null);
  const [message, setMessage] = useState("");
  const [error, setError] = useState("");
  const [membership, setMembership] = useState<"add" | Attendee>();
  const [available, setAvailable] = useState<Attendee[] | null>(null);
  const [selectedId, setSelectedId] = useState("");
  const [membershipBusy, setMembershipBusy] = useState(false);
  const [membershipError, setMembershipError] = useState("");
  const sectionId = section.id;

  const refresh = useCallback(async () => {
    try {
      setRoster(await listRoster(sectionId));
      setError("");
    } catch (reason) {
      setError(String(reason));
    }
  }, [sectionId]);

  useEffect(() => { void refresh(); }, [refresh]);

  const filtered = (roster ?? []).filter(({ attendee }) => {
    const matches = [attendee.fullName, attendee.attendeeCode, attendee.email]
      .some((value) => value.toLowerCase().includes(query.trim().toLowerCase()));
    return matches && (status === "all" || attendee.status === status);
  }).sort((a, b) => (descending ? -1 : 1) * a.attendee.fullName.localeCompare(b.attendee.fullName));

  const profile = roster?.find(({ attendee }) => attendee.id === profileId);

  async function save(attendee: Attendee) {
    if (edit) await updateAttendee(attendee);
    else await registerAttendee(sectionId, attendee);
    await refresh();
    onRosterChange();
  }

  async function openExisting() {
    setMembershipError("");
    setSelectedId("");
    setAvailable(null);
    setMembership("add");
    setMembershipBusy(true);
    try {
      const [people, currentRoster] = await Promise.all([listAttendees(), listRoster(sectionId)]);
      const members = new Set(currentRoster.map(({ attendee }) => attendee.id));
      setAvailable(people.filter((person) => !members.has(person.id)));
    } catch (reason) {
      setMembershipError(String(reason));
    } finally {
      setMembershipBusy(false);
    }
  }

  async function saveMembership() {
    if (!membership || membershipBusy || (membership === "add" && !selectedId)) return;
    setMembershipBusy(true);
    setMembershipError("");
    try {
      if (membership === "add") {
        await addExistingAttendee(sectionId, selectedId);
        setMessage("Attendee added to this section.");
      } else {
        await removeSectionAttendee(sectionId, membership.id);
        setMessage(`${membership.fullName} removed from this section.`);
      }
      setMembership(undefined);
      await refresh();
      onRosterChange();
    } catch (reason) {
      setMembershipError(String(reason));
    } finally {
      setMembershipBusy(false);
    }
  }

  return (
    <>
      <Button className="desktop-crumb" appearance="subtle" icon={<ArrowLeftRegular />} onClick={onBack}>
        Sections{section.code ? ` / ${section.code}` : ""}
      </Button>
      <h1 className="desktop-section-title">{section.name}</h1>
      {section.description && <p className="desktop-section-description">{section.description}</p>}
      {!showAttendees ? (
        <SessionsView sectionId={sectionId} sectionName={section.name} initialSessionId={resumeId}
          createOnEntry={sessionEntry !== "sessions"} startOnEntry={sessionEntry === "first-session"}
          onOpenAttendees={() => { setSessionEntry("sessions"); setShowAttendees(true); }}
          onCloseCurrent={() => { setResumeId(undefined); onRosterChange(); }} />
      ) : (
        <>
          <Button appearance="subtle" icon={<ArrowLeftRegular />} onClick={() => setShowAttendees(false)}>Back to sessions</Button>
          <h2>Attendees</h2>
          <p>Register people for this section so they can be selected for its sessions.</p>
          <div className="desktop-command">
            <Input value={query} onChange={(_, data) => setQuery(data.value)} contentBefore={<SearchRegular />}
              placeholder="Search attendees" aria-label="Search attendees" />
            <Select value={status} onChange={(_, data) => setStatus(data.value)} aria-label="Attendee status">
              <option value="all">All statuses</option><option value="Active">Active</option><option value="Inactive">Inactive</option>
            </Select>
            <div className="desktop-command-actions">
              <Button appearance="outline" icon={<DocumentRegular />} onClick={() => setOpenImport(true)}>Import CSV</Button>
              <Button appearance="outline" onClick={() => void openExisting()}>Add existing</Button>
              <Button appearance="primary" icon={<AddRegular />} onClick={() => setEdit(null)}>Add attendee</Button>
            </div>
          </div>
          {message && <p role="status">{message}</p>}
          {error && <p role="alert">{error} <Button onClick={refresh}>Try again</Button></p>}
          <div className="desktop-table">
            <table>
              <thead><tr>
                <th aria-sort={descending ? "descending" : "ascending"}><button className="desktop-sort" onClick={() => setDescending(!descending)}>Name {descending ? "\u2193" : "\u2191"}</button></th>
                <th>Attendee ID</th><th>Email</th><th>Status</th><th>Phone enrollment</th><th aria-label="Actions" />
              </tr></thead>
              <tbody>
                {filtered.map(({ attendee, enrolled }) => (
                  <tr key={attendee.id}>
                    <td><button className="desktop-link desktop-attendee-name" onClick={() => setProfileId(attendee.id)}>{attendee.fullName}</button></td>
                    <td>{attendee.attendeeCode}</td><td>{attendee.email || "\u2014"}</td>
                    <td><span className={attendee.status === "Active" ? "roster-dot roster-dot-active" : "roster-dot"} />{attendee.status}</td>
                    <td>{enrolled ? "Enrolled" : "Not enrolled"}</td>
                    <td><Menu><MenuTrigger disableButtonEnhancement><Button appearance="subtle" icon={<MoreHorizontalRegular />} aria-label={`Actions for ${attendee.fullName}`} /></MenuTrigger>
                      <MenuPopover><MenuList><MenuItem onClick={() => setEdit(attendee)}>Edit attendee</MenuItem>
                        <MenuItem onClick={() => setDevice(attendee)}>Manage device</MenuItem>
                        <MenuItem onClick={() => { setMembershipError(""); setMembership(attendee); }}>Remove from section</MenuItem></MenuList></MenuPopover>
                    </Menu></td>
                  </tr>
                ))}
                {!filtered.length && <tr><td className="desktop-empty" colSpan={6}>
                  {error ? "Attendees unavailable." : !roster ? "Loading attendees..." : query || status !== "all" ? "No attendees match these filters." : "No attendees yet."}
                </td></tr>}
              </tbody>
            </table>
            {roster && <div className="desktop-table-footer">{filtered.length} of {roster.length} attendees</div>}
          </div>
        </>
      )}
      <Dialog open={membership !== undefined} onOpenChange={(_, data) => {
        if (!data.open && !membershipBusy) setMembership(undefined);
      }}>
        <DialogSurface>
          <DialogBody>
            <DialogTitle>{membership === "add" ? "Add existing attendee" : "Remove attendee from section?"}</DialogTitle>
            <DialogContent>
              {membership === "add" ? (
                available?.length ? <Field label="Attendee">
                  <Select value={selectedId} onChange={(_, data) => setSelectedId(data.value)} disabled={membershipBusy}>
                    <option value="">Select an attendee</option>
                    {available.map((person) => <option key={person.id} value={person.id}>{person.fullName} ({person.attendeeCode})</option>)}
                  </Select>
                </Field> : <p>{membershipBusy ? "Loading attendees…" : available ? "Everyone is already in this section, or there are no existing attendees." : ""}</p>
              ) : membership && <p>Remove <strong>{membership.fullName}</strong> from {section.name}? Their attendee record and session history are kept.</p>}
              {membershipError && <p role="alert">{membershipError}</p>}
            </DialogContent>
            <DialogActions>
              <Button disabled={membershipBusy} onClick={() => setMembership(undefined)}>Cancel</Button>
              <Button appearance="primary" disabled={membershipBusy || (membership === "add" && !selectedId)} onClick={() => void saveMembership()}>
                {membership === "add" ? "Add to section" : "Remove from section"}
              </Button>
            </DialogActions>
          </DialogBody>
        </DialogSurface>
      </Dialog>
      {profile && <AttendeeProfile person={profile} section={section} onClose={() => setProfileId(undefined)}
        onEdit={() => { setProfileId(undefined); setEdit(profile.attendee); }}
        onDevices={() => { setProfileId(undefined); setDevice(profile.attendee); }} />}
      <AttendeeDialog open={edit !== undefined} attendee={edit ?? null} sectionName={section.name} registrationFields={section.registration_fields} onSave={save}
        onOpenChange={(open) => { if (!open) setEdit(undefined); }} />
      <CsvImportDialog open={openImport} sectionId={sectionId} sectionName={section.name} registrationFields={section.registration_fields} attendeeIds={(roster ?? []).map(({ attendee }) => attendee.id)}
        onOpenChange={setOpenImport} onImportComplete={(summary) => {
          setMessage(`${summary.imported} imported, ${summary.updated} updated, ${summary.skipped} skipped, ${summary.errors} errors.`);
          void refresh();
          onRosterChange();
        }} />
      <DeviceDialog open={device !== null} attendee={device} onOpenChange={(open) => {
        if (!open) { setDevice(null); void refresh(); }
      }} />
    </>
  );
}
