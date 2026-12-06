import { useEffect, useState, type FormEvent } from "react";
import { Button, Checkbox, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Field, Input, Spinner, Textarea } from "@fluentui/react-components";
import type { Attendee } from "../../attendees/lib/attendeeModel";
import { listRoster } from "../../sections/sectionService";
import type { Session } from "../lib/sessionModel";
import { getSessionEligibilitySelection, type SessionSetup } from "../lib/sessionService";
import { VenueLocationFields, locationFromDraft, useSessionVenue } from "./SessionLocationSettings";

interface Props {
    open: boolean;
    onOpenChange: (open: boolean) => void;
    session: Session | null;
    sectionId?: string;
    sectionName?: string;
    startOnSave?: boolean;
    onSave: (session: Session, setup?: SessionSetup) => Promise<void>;
}

const blank = { name: "", date: "", startTime: "", endTime: "", location: "", expectedAttendees: "", description: "" };

export default function SessionDialog({ open, onOpenChange, session, sectionId, sectionName, startOnSave = false, onSave }: Props) {
    const [form, setForm] = useState(blank);
    const [saving, setSaving] = useState(false);
    const [error, setError] = useState("");
    const [people, setPeople] = useState<Attendee[]>();
    const [selected, setSelected] = useState<string[] | null>(null);
    const [eligibilityError, setEligibilityError] = useState("");
    const [retryEligibility, setRetryEligibility] = useState(0);
    const canEditVenue = !session || ["Scheduled", "In Progress", "Paused"].includes(session.status);
    const canEditEligibility = Boolean(sectionId && (!session || session.status === "Scheduled"));
    const venue = useSessionVenue(canEditVenue ? session?.id : undefined);
    const setupPending = (canEditVenue && (venue.saved === undefined || venue.capturing)) || (canEditEligibility && !people);

    useEffect(() => {
        if (!open || !sectionId || !canEditEligibility) return;
        let current = true;
        Promise.all([listRoster(sectionId), session ? getSessionEligibilitySelection(session.id) : Promise.resolve(null)])
            .then(([roster, selection]) => {
                if (!current) return;
                const active = roster.map(({ attendee }) => attendee).filter(({ status }) => status === "Active");
                setPeople(active);
                setSelected(selection === null ? null : active.filter(({ id }) => selection.includes(id)).map(({ id }) => id));
            }).catch((reason) => { if (current) setEligibilityError(String(reason)); });
        return () => { current = false; };
    }, [open, sectionId, canEditEligibility, session, retryEligibility]);

    useEffect(() => {
        if (!open) return;
        setForm(session ? {
            name: session.name,
            date: session.date,
            startTime: session.startTime,
            endTime: session.endTime ?? "",
            location: session.location,
            expectedAttendees: session.expectedAttendees == null ? "" : String(session.expectedAttendees),
            description: session.description,
        } : blank);
        setError("");
    }, [open, session]);

    function change(field: keyof typeof blank, value: string) {
        setForm((previous) => ({ ...previous, [field]: value }));
        setError("");
    }

    async function save(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        if (saving || setupPending || !form.name.trim() || !form.date || !form.startTime) return;
        if (form.endTime && form.endTime <= form.startTime) {
            setError("End time must be after the start time.");
            return;
        }
        const expectedAttendees = form.expectedAttendees.trim() === "" ? null : Number(form.expectedAttendees);
        if (expectedAttendees !== null && (!Number.isSafeInteger(expectedAttendees) || expectedAttendees < 0)) {
            setError("Enter a whole number of expected attendees.");
            return;
        }
        setSaving(true);
        setError("");
        try {
            const setup = canEditVenue ? { location: locationFromDraft(venue.draft), attendee_ids: selected } : undefined;
            await onSave({
                ...form,
                expectedAttendees,
                id: session?.id ?? crypto.randomUUID(),
                name: form.name.trim(),
                location: form.location.trim(),
                description: form.description.trim(),
                endTime: form.endTime || null,
                eligibleAttendeeIds: session?.eligibleAttendeeIds ?? [],
                status: session?.status ?? "Scheduled",
                createdAt: session?.createdAt ?? new Date().toISOString(),
                updatedAt: session?.updatedAt ?? null,
            }, setup);
            onOpenChange(false);
        } catch (reason) {
            setError(String(reason));
        } finally {
            setSaving(false);
        }
    }

    return <Dialog open={open} onOpenChange={(_, data) => { if (!saving) onOpenChange(data.open); }}>
        <DialogSurface className="session-form-dialog" style={{ maxWidth: 560 }}>
            <form onSubmit={save}>
                <DialogBody>
                    <DialogTitle>{session ? "Edit session" : startOnSave ? "Create your first session" : "Create session"}</DialogTitle>
                    <DialogContent className="rollcall-dialog-fields">
                        {sectionName && <p>{sectionName}</p>}
                        <Field label="Session name" required><Input required value={form.name} onChange={(_, data) => change("name", data.value)} /></Field>
                        <div className="session-form-time">
                            <Field label="Date" required><Input required type="date" value={form.date} onChange={(_, data) => change("date", data.value)} /></Field>
                            <Field label="Start time" required><Input required type="time" value={form.startTime} onChange={(_, data) => change("startTime", data.value)} /></Field>
                            <Field label="End time"><Input type="time" value={form.endTime} onChange={(_, data) => change("endTime", data.value)} /></Field>
                        </div>
                        <Field label="Expected attendees (optional)" hint="Planned headcount for this session.">
                            <Input type="number" min={0} step={1} value={form.expectedAttendees} onChange={(_, data) => change("expectedAttendees", data.value)} />
                        </Field>
                        <Field label="Venue (optional)"><Input value={form.location} onChange={(_, data) => change("location", data.value)} /></Field>
                        {canEditVenue && <section className="session-venue-panel" aria-label="Venue and attendance radius">
                            <h3>Venue and attendance radius</h3>
                            <VenueLocationFields venue={venue} disabled={saving} />
                        </section>}
                        {canEditEligibility && <section className="session-venue-panel" aria-label="Session eligibility">
                            <h3>Session eligibility</h3>
                            {eligibilityError ? <div role="alert">{eligibilityError} <Button type="button" size="small"
                                onClick={() => { setEligibilityError(""); setRetryEligibility((value) => value + 1); }}>Try again</Button></div>
                            : !people ? <Spinner size="tiny" label="Loading section attendees" /> : <>
                                <Checkbox label="Include all active attendees" checked={selected === null} disabled={saving}
                                    onChange={(_, data) => setSelected(data.checked ? null : people.map(({ id }) => id))} />
                                <p className="session-venue-note">{selected === null
                                    ? `${people.length} currently active. The eligible list is saved when the session starts.`
                                    : `${selected.length} selected for this session.`}</p>
                                {selected !== null && <div className="desktop-eligibility">
                                    {people.map((attendee) => <Checkbox key={attendee.id} disabled={saving} checked={selected.includes(attendee.id)}
                                        label={`${attendee.fullName} (${attendee.attendeeCode})`} onChange={(_, data) =>
                                            setSelected((previous) => data.checked
                                                ? [...(previous ?? []), attendee.id]
                                                : (previous ?? []).filter((id) => id !== attendee.id))} />)}
                                </div>}
                            </>}
                        </section>}
                        <details><summary>Description (optional)</summary>
                            <Field label="Session description"><Textarea value={form.description} onChange={(_, data) => change("description", data.value)} /></Field>
                        </details>
                        {error && <p role="alert">{error}</p>}
                    </DialogContent>
                    <DialogActions>
                        <Button type="button" disabled={saving} onClick={() => onOpenChange(false)}>Cancel</Button>
                        <Button type="submit" appearance="primary" disabled={saving || setupPending || !form.name.trim() || !form.date || !form.startTime}>
                            {saving ? "Saving..." : session ? "Save changes" : startOnSave ? "Create and start session" : "Create session"}
                        </Button>
                    </DialogActions>
                </DialogBody>
            </form>
        </DialogSurface>
    </Dialog>;
}
