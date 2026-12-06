import { useState } from "react";
import { registrationFieldLabels, type RegistrationField } from "../../sections/registrationFields";
import { Button, Dialog, DialogActions, DialogBody, DialogContent, DialogSurface, DialogTitle } from "@fluentui/react-components";
import { open as pickFile } from "@tauri-apps/plugin-dialog";
import { downloadCsv } from "../../../lib/csvDownload";
import { confirmCsvImport, downloadCsvTemplate, exportAttendeesCsv, previewCsvImport,
  type CsvImportPreview, type ImportSummary } from "../lib/attendeeService";

interface Props {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onImportComplete: (summary: ImportSummary) => void;
  sectionId?: string;
  sectionName?: string;
  registrationFields?: RegistrationField[] | null;
  attendeeIds?: string[];
}

export default function CsvImportDialog({ open, onOpenChange, onImportComplete, sectionId, sectionName, registrationFields, attendeeIds }: Props) {
  const [file, setFile] = useState<{ path: string; preview: CsvImportPreview }>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const requiredColumns = registrationFields && ["Full Name", ...registrationFields.map((field) => registrationFieldLabels[field])];

  function close() {
    setFile(undefined);
    setError("");
    onOpenChange(false);
  }

  async function run(action: () => Promise<void>) {
    setBusy(true);
    setError("");
    try { await action(); } catch (reason) { setError(String(reason)); }
    finally { setBusy(false); }
  }

  return <Dialog open={open} onOpenChange={(_, data) => { if (!data.open && !busy) close(); }}>
    <DialogSurface>
      <DialogBody>
        <DialogTitle>Import or export a roster</DialogTitle>
        <DialogContent>
          {sectionName && <p>{sectionName}</p>}
          {requiredColumns && <p>Required columns for this section: {requiredColumns.join(", ")}.</p>}
          <div className="desktop-command">
            <Button disabled={busy} onClick={() => run(async () => {
              const path = await pickFile({ multiple: false, filters: [{ name: "CSV files", extensions: ["csv"] }] });
              if (!path) return;
              setFile(undefined);
              setFile({ path, preview: await previewCsvImport(path, sectionId) });
            })}>Choose CSV file</Button>
            <Button disabled={busy} appearance="subtle" onClick={() => run(async () =>
              downloadCsv(requiredColumns ? requiredColumns.join(",") + "\r\n" : await downloadCsvTemplate(), "rollcall-roster-template.csv"))}>Download template</Button>
            <Button disabled={busy} appearance="subtle" onClick={() => run(async () =>
              downloadCsv(await exportAttendeesCsv(attendeeIds), "rollcall-roster.csv"))}>Export roster</Button>
          </div>
          {file && <>
            <p><strong>{file.path.split(/[\\/]/).pop()}</strong></p>
            <p>{file.preview.valid_records.length} ready to import, {file.preview.duplicate_records.length} duplicates, {file.preview.invalid_records.length} invalid.</p>
            {file.preview.valid_records.length > 0 && <div className="desktop-table"><table>
              <thead><tr><th>Name</th><th>Attendee ID</th></tr></thead>
              <tbody>{file.preview.valid_records.slice(0, 8).map((row) => <tr key={row.row_number}><td>{row.full_name}</td><td>{row.attendee_code || "Assigned on import"}</td></tr>)}</tbody>
            </table></div>}
            {file.preview.invalid_records.length > 0 && <ul>{file.preview.invalid_records.slice(0, 8).map((row) =>
              <li key={row.row_number}>Row {row.row_number}: {row.errors.join(", ")}</li>)}</ul>}
            <p>Duplicate and invalid rows are skipped.</p>
          </>}
          {error && <p role="alert">{error}</p>}
        </DialogContent>
        <DialogActions>
          <Button disabled={busy} onClick={close}>Close</Button>
          <Button disabled={busy || !file?.preview.valid_records.length} appearance="primary" onClick={() => run(async () => {
            if (!file) return;
            onImportComplete(await confirmCsvImport(file.path, "skip", [], sectionId));
            close();
          })}>{busy ? "Working..." : "Import attendees"}</Button>
        </DialogActions>
      </DialogBody>
    </DialogSurface>
  </Dialog>;
}
