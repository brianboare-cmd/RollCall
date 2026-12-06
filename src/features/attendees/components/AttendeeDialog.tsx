import { useEffect, useState, type FormEvent } from "react";
import { Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle, Field, Input, Select } from "@fluentui/react-components";
import { registrationFieldLabels, type RegistrationField } from "../../sections/registrationFields";
import type { Attendee } from "../lib/attendeeModel";

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  attendee: Attendee | null;
  onSave: (attendee: Attendee) => Promise<void>;
  sectionName?: string;
  registrationFields?: RegistrationField[] | null;
}

const blank = { fullName: "", attendeeCode: "", email: "", phone: "", organisation: "", department: "", status: "Active" as const };

export default function AttendeeDialog({ open, onOpenChange, attendee, onSave, sectionName, registrationFields }: Props) {
  const [form, setForm] = useState<Pick<Attendee, keyof typeof blank>>(blank);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const standard = registrationFields == null;
  const showId = standard || registrationFields.includes("attendee_id");
  const ready = form.fullName.trim() && (!showId || form.attendeeCode.trim());

  useEffect(() => {
    if (open) { setForm(attendee ?? blank); setError(""); }
  }, [open, attendee]);

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (saving || !ready) return;
    setSaving(true);
    setError("");
    const now = new Date().toISOString();
    try {
      await onSave({
        ...form,
        fullName: form.fullName.trim(),
        attendeeCode: showId || attendee ? form.attendeeCode.trim() : "",
        email: form.email.trim(),
        id: attendee?.id ?? "",
        registrationDate: attendee?.registrationDate ?? now.slice(0, 10),
        createdAt: attendee?.createdAt ?? now,
        updatedAt: now,
      });
      onOpenChange(false);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  }

  function change<K extends keyof typeof blank>(key: K, value: Attendee[K]) {
    setForm((previous) => ({ ...previous, [key]: value }));
  }

  return <Dialog open={open} onOpenChange={(_, data) => { if (!saving) onOpenChange(data.open); }}>
    <DialogSurface style={{ maxWidth: 480 }}>
      <form onSubmit={save}>
        <DialogBody>
          <DialogTitle>{attendee ? "Edit attendee" : "Add attendee"}</DialogTitle>
          <DialogContent className="rollcall-dialog-fields">
            {sectionName && <p>{sectionName}</p>}
            <Field label="Full name" required><Input value={form.fullName} required onChange={(_, data) => change("fullName", data.value)} /></Field>
            {showId && <Field label="Attendee ID" required><Input value={form.attendeeCode} required onChange={(_, data) => change("attendeeCode", data.value)} /></Field>}
            {standard ? <>
            <Field label="Email"><Input type="email" value={form.email} onChange={(_, data) => change("email", data.value)} /></Field>
            <details>
              <summary>Additional details</summary>
              <Field label="Phone number"><Input type="tel" value={form.phone} onChange={(_, data) => change("phone", data.value)} /></Field>
              <Field label="Organisation"><Input value={form.organisation} onChange={(_, data) => change("organisation", data.value)} /></Field>
              <Field label="Department or group"><Input value={form.department} onChange={(_, data) => change("department", data.value)} /></Field>
            </details>
            </> : registrationFields.filter((field) => field !== "attendee_id").map((field) => (
              <Field key={field} label={registrationFieldLabels[field]} required={!attendee}>
                <Input value={form[field]} required={!attendee} type={field === "email" ? "email" : field === "phone" ? "tel" : "text"}
                  onChange={(_, data) => change(field, data.value)} />
              </Field>
            ))}
            {attendee && <Field label="Roster status">
              <Select value={form.status} onChange={(_, data) => change("status", data.value === "Inactive" ? "Inactive" : "Active")}>
                <option value="Active">Active</option><option value="Inactive">Inactive</option>
              </Select>
            </Field>}
            {error && <p role="alert">{error}</p>}
          </DialogContent>
          <DialogActions>
            <Button type="button" disabled={saving} onClick={() => onOpenChange(false)}>Cancel</Button>
            <Button type="submit" appearance="primary" disabled={saving || !ready}>
              {saving ? "Saving..." : attendee ? "Save changes" : "Add attendee"}
            </Button>
          </DialogActions>
        </DialogBody>
      </form>
    </DialogSurface>
  </Dialog>;
}
