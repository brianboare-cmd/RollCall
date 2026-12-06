import { useRef, useState, type FormEvent } from "react";
import { Button, Field, Input, Textarea } from "@fluentui/react-components";
import { ArrowLeftRegular, CheckmarkRegular } from "@fluentui/react-icons";
import { saveSection, type Section } from "./sectionService";
import { matchesRegistrationPreset, registrationChoices, registrationFieldLabels, registrationPresets, type RegistrationField } from "./registrationFields";

interface Props {
  section?: Section;
  first?: boolean;
  onBack: () => void;
  onSaved: (id: string) => void | Promise<void>;
}

export default function SectionForm({ section, first, onBack, onSaved }: Props) {
  const savedId = useRef(section?.id);
  const [name, setName] = useState(section?.name ?? "");
  const [code, setCode] = useState(section?.code ?? "");
  const [description, setDescription] = useState(section?.description ?? "");
  const [registrationFields, setRegistrationFields] = useState<RegistrationField[] | null>(section?.registration_fields ?? null);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (saving) return;
    setSaving(true);
    setError("");
    try {
      const id = await saveSection({ name, code, description, registration_fields: registrationFields }, savedId.current);
      savedId.current = id;
      await onSaved(id);
    } catch (reason) {
      setError(String(reason));
    } finally {
      setSaving(false);
    }
  }

  return (
    <form className="section-form" onSubmit={submit}>
      <Button type="button" appearance="subtle" icon={<ArrowLeftRegular />} onClick={onBack} disabled={saving}>Back</Button>
      <h1>{section ? "Edit section" : first ? "Create your first section" : "Create section"}</h1>
      <p>A section keeps a roster and its attendance sessions together.</p>
      <Field label="Section name" required>
        <Input required value={name} onChange={(_, data) => setName(data.value)} placeholder="e.g. Fundamentals of Computer Science - Group A" />
      </Field>
      <Field label="Section code (optional)">
        <Input value={code} onChange={(_, data) => setCode(data.value)} placeholder="e.g. CS101-A" />
      </Field>
      <Field label="Description (optional)">
        <Textarea value={description} onChange={(_, data) => setDescription(data.value)} resize="vertical" />
      </Field>
      <fieldset className="section-registration">
        <legend>Registration fields</legend>
        <div className="section-registration-presets" role="group" aria-label="Registration presets">
          {registrationPresets.map(({ label, fields }) => <Button key={label} type="button" size="small" appearance="outline"
            aria-pressed={matchesRegistrationPreset(registrationFields, fields)} onClick={() => setRegistrationFields(fields)}>{label}</Button>)}
        </div>
        {registrationFields ? <>
          <p>Choose the details to require when someone registers. Full name is always required.</p>
          <div className="section-registration-choices" role="group" aria-label="Choose registration fields">
            <span className="section-registration-chip section-registration-fixed"><CheckmarkRegular aria-hidden="true" />Full name</span>
            {registrationChoices.map((field) => {
              const picked = registrationFields.includes(field);
              return <button key={field} type="button" className="section-registration-chip" aria-pressed={picked}
                onClick={() => setRegistrationFields((previous) => picked ? (previous ?? []).filter((item) => item !== field) : [...(previous ?? []), field])}>
                {picked && <CheckmarkRegular aria-hidden="true" />}{registrationFieldLabels[field]}
              </button>;
            })}
          </div>
        </> : <>
          <p>Standard requires full name and attendee ID. Other contact details are optional.</p>
          <Button type="button" size="small" onClick={() => setRegistrationFields(["attendee_id"])}>Choose fields</Button>
        </>}
      </fieldset>
      {error && <p role="alert">{error}</p>}
      <Button className="section-form-submit" appearance="primary" type="submit" disabled={!name.trim() || saving}>
        {saving ? "Saving..." : section ? "Save changes" : "Create section"}
      </Button>
    </form>
  );
}
