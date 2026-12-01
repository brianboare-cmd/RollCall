import {
  useState,
  useCallback,
} from "react";
import {
  Dialog,
  DialogTrigger,
  DialogSurface,
  DialogBody,
  DialogTitle,
  DialogContent,
  DialogActions,
  Button,
  Checkbox,
} from "@fluentui/react-components";
import { open as openFileDialog } from "@tauri-apps/plugin-dialog";
import {
  previewCsvImport,
  confirmCsvImport,
  downloadCsvTemplate,
  exportAttendeesCsv,
  type CsvImportPreview,
  type ImportSummary,
} from "../lib/attendeeService";

interface CsvImportDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onImportComplete: (summary: ImportSummary) => void;
}

export default function CsvImportDialog({
  open,
  onOpenChange,
  onImportComplete,
}: CsvImportDialogProps) {
  const [preview, setPreview] = useState<CsvImportPreview | null>(null);
  const [selectedFilePath, setSelectedFilePath] = useState<string | null>(null);
  const [fileName, setFileName] = useState<string>("");
  const [loading, setLoading] = useState(false);
  const [importing, setImporting] = useState(false);
  const [importError, setImportError] = useState<string | null>(null);
  const [exportError, setExportError] = useState<string | null>(null);
  const [duplicateHandling, setDuplicateHandling] = useState<"skip" | "update">("skip");
  const [updateIds, setUpdateIds] = useState<Set<string>>(new Set());

  const handleSelectFile = useCallback(async () => {
    try {
      setLoading(true);
      setImportError(null);
      const selected = await openFileDialog({
        multiple: false,
        filters: [
          {
            name: "CSV files",
            extensions: ["csv"],
          },
        ],
      });

      if (!selected) {
        return;
      }

      const filePath = selected;
      setSelectedFilePath(filePath);
      setFileName(filePath.split(/[\\/]/).pop() ?? filePath);

      const previewData = await previewCsvImport(filePath);
      setPreview(previewData);
    } catch (err) {
      setImportError(
        err instanceof Error ? err.message : "Failed to select or parse file"
      );
    } finally {
      setLoading(false);
    }
  }, []);

  const handleDownloadTemplate = useCallback(async () => {
    try {
      setLoading(true);
      const template = await downloadCsvTemplate();
      const blob = new Blob([template], { type: "text/csv;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = "rollcall-attendees-template.csv";
      document.body.appendChild(link);
      link.click();
      document.body.removeChild(link);
      URL.revokeObjectURL(url);
    } catch (err) {
      setImportError(
        err instanceof Error ? err.message : "Failed to download template"
      );
    } finally {
      setLoading(false);
    }
  }, []);

  const handleToggleUpdate = useCallback((code: string) => {
    setUpdateIds((prev) => {
      const next = new Set(prev);
      if (next.has(code)) {
        next.delete(code);
      } else {
        next.add(code);
      }
      return next;
    });
  }, []);

  const handleImport = useCallback(async () => {
    if (!selectedFilePath || !preview) return;

    setImporting(true);
    setImportError(null);

    try {
      const summary = await confirmCsvImport(
        selectedFilePath,
        duplicateHandling,
        Array.from(updateIds)
      );
      onImportComplete(summary);
      onOpenChange(false);
    } catch (err) {
      setImportError(
        err instanceof Error ? err.message : "Import failed"
      );
    } finally {
      setImporting(false);
    }
  }, [selectedFilePath, preview, duplicateHandling, updateIds, onImportComplete, onOpenChange]);

  const handleExport = useCallback(async () => {
    try {
      setLoading(true);
      setExportError(null);
      const csv = await exportAttendeesCsv();
      const blob = new Blob([csv], { type: "text/csv;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = `rollcall-attendees-${new Date().toISOString().split("T")[0]}.csv`;
      document.body.appendChild(link);
      link.click();
      document.body.removeChild(link);
      URL.revokeObjectURL(url);
    } catch (err) {
      setExportError(
        err instanceof Error ? err.message : "Export failed"
      );
    } finally {
      setLoading(false);
    }
  }, []);

  if (!preview) {
    return (
      <>
        <DialogTrigger>
          <div style={{ display: "flex", gap: "8px", alignItems: "center" }}>
            <Button
              icon={<span style={{ fontSize: 16 }}>↑</span>}
              title="Import CSV"
              appearance="subtle"
              disabled={loading}
              onClick={handleSelectFile}
            >
              Import CSV
            </Button>

            <Button
              icon={<span style={{ fontSize: 16 }}>↓</span>}
              title="Export"
              appearance="subtle"
              disabled={loading}
              onClick={handleExport}
            >
              Export
            </Button>

            <Button
              icon={<span style={{ fontSize: 16 }}>⇣</span>}
              title="Download CSV Template"
              appearance="subtle"
              disabled={loading}
              onClick={handleDownloadTemplate}
            >
              Template
            </Button>
          </div>
        </DialogTrigger>

        <Dialog
          open={open}
          onOpenChange={(_ev, data) => {
            onOpenChange(data.open);
            if (!data.open) {
              setPreview(null);
              setSelectedFilePath(null);
              setFileName("");
              setImportError(null);
              setExportError(null);
              setUpdateIds(new Set());
              setDuplicateHandling("skip");
            }
          }}
          modalType="modal"
        >
          <DialogSurface>
            <DialogBody>
              <DialogTitle>Import Attendees from CSV</DialogTitle>
              <DialogContent>
                <div style={{ fontWeight: 600, marginBottom: "12px" }}>
                  No file selected.
                </div>
                <div style={{ marginTop: "16px", display: "flex", gap: "12px" }}>
                  <Button
                    appearance="primary"
                    onClick={handleSelectFile}
                    disabled={loading}
                  >
                    Select CSV File
                  </Button>
                  <Button
                    appearance="subtle"
                    onClick={handleDownloadTemplate}
                    disabled={loading}
                  >
                    Download Template
                  </Button>
                </div>
                <div style={{ marginTop: "12px", fontSize: "12px", color: "#605e5c" }}>
                  Supported columns: Full Name, Attendee ID, Email, Phone,
                  Organisation, Department, Status. Full Name is required.
                </div>
              </DialogContent>
              <DialogActions>
                <Button
                  appearance="subtle"
                  onClick={() => onOpenChange(false)}
                >
                  Close
                </Button>
              </DialogActions>
            </DialogBody>
          </DialogSurface>
        </Dialog>

        {exportError && (
          <div
            style={{
              position: "fixed",
              top: "20px",
              right: "20px",
              padding: "12px 24px",
              background: "#fdecea",
              color: "#c42b29",
              border: "1px solid #f1bab5",
              borderRadius: "4px",
              zIndex: 1000,
            }}
          >
            {exportError}
          </div>
        )}
      </>
    );
  }

  const validCount = preview.valid_records.length;
  const invalidCount = preview.invalid_records.length;
  const duplicateCount = preview.duplicate_records.length;
  const canImport = validCount > 0 && invalidCount === 0;
  const duplicateRecordsForUpdate = preview.duplicate_records.filter(
    (r) => r.duplicate_type === "existing_db"
  );

  return (
    <>
      <DialogTrigger>
        <div style={{ display: "flex", gap: "8px", alignItems: "center" }}>
          <Button
            icon={<span style={{ fontSize: 16 }}>↑</span>}
            title="Import CSV"
            appearance="subtle"
            disabled={loading}
            onClick={handleSelectFile}
          >
            Import CSV
          </Button>

          <Button
            icon={<span style={{ fontSize: 16 }}>↓</span>}
            title="Export"
            appearance="subtle"
            disabled={loading}
            onClick={handleExport}
          >
            Export
          </Button>

          <Button
            icon={<span style={{ fontSize: 16 }}>⇣</span>}
            title="Download CSV Template"
            appearance="subtle"
            disabled={loading}
            onClick={handleDownloadTemplate}
          >
            Template
          </Button>
        </div>
      </DialogTrigger>

      <Dialog
        open={open}
        onOpenChange={(_ev, data) => {
          onOpenChange(data.open);
          if (!data.open) {
            setPreview(null);
            setSelectedFilePath(null);
            setFileName("");
            setImportError(null);
            setExportError(null);
            setUpdateIds(new Set());
            setDuplicateHandling("skip");
          }
        }}
        modalType="modal"
      >
        <DialogSurface>
          <DialogBody>
            <DialogTitle>Import Attendees from CSV</DialogTitle>
            <DialogContent>
              <div style={{ fontWeight: 600, marginBottom: "4px" }}>
                File: {fileName}
              </div>
              <div style={{ fontSize: "12px", color: "#605e5c", marginBottom: "16px" }}>
                Total records: {preview.total_records}
              </div>

              <div
                style={{
                  marginTop: "16px",
                  display: "flex",
                  gap: "16px",
                  flexWrap: "wrap",
                }}
              >
                <div
                  style={{
                    flex: 1,
                    minWidth: "200px",
                    padding: "12px",
                    background: "#f3f2f1",
                    borderRadius: "4px",
                  }}
                >
                  <div
                    style={{
                      fontWeight: 600,
                      color: "#107c10",
                      fontSize: "11px",
                      textTransform: "uppercase",
                      letterSpacing: "0.04em",
                      marginBottom: "8px",
                    }}
                  >
                    Valid ({validCount})
                  </div>
                  {preview.valid_records.map((r) => (
                    <div
                      key={r.row_number}
                      style={{ fontSize: "12px", marginTop: "4px", color: "#323130" }}
                    >
                      {r.attendee_code} — {r.full_name}
                    </div>
                  ))}
                </div>

                {duplicateCount > 0 && (
                  <div
                    style={{
                      flex: 1,
                      minWidth: "200px",
                      padding: "12px",
                      background: "#fff4dd",
                      borderRadius: "4px",
                    }}
                  >
                    <div
                      style={{
                        fontWeight: 600,
                        color: "#d83b01",
                        fontSize: "11px",
                        textTransform: "uppercase",
                        letterSpacing: "0.04em",
                        marginBottom: "8px",
                      }}
                    >
                      Duplicates ({duplicateCount})
                    </div>
                    {preview.duplicate_records.map((r) => (
                      <div
                        key={r.row_number}
                        style={{ fontSize: "12px", marginTop: "4px", color: "#323130" }}
                      >
                        {r.attendee_code} — {r.full_name}
                        <span
                          style={{
                            fontSize: "10px",
                            color: "#d83b01",
                            marginLeft: "6px",
                          }}
                        >
                          (
                          {r.duplicate_type === "existing_db"
                            ? "exists in database"
                            : "duplicate in file"}
                          )
                        </span>
                      </div>
                    ))}
                  </div>
                )}

                {invalidCount > 0 && (
                  <div
                    style={{
                      flex: 1,
                      minWidth: "200px",
                      padding: "12px",
                      background: "#fdecea",
                      borderRadius: "4px",
                    }}
                  >
                    <div
                      style={{
                        fontWeight: 600,
                        color: "#c42b29",
                        fontSize: "11px",
                        textTransform: "uppercase",
                        letterSpacing: "0.04em",
                        marginBottom: "8px",
                      }}
                    >
                      Invalid ({invalidCount})
                    </div>
                    {preview.invalid_records.map((r) => (
                      <div
                        key={r.row_number}
                        style={{ fontSize: "12px", marginTop: "4px", color: "#323130" }}
                      >
                        Row {r.row_number}: {r.errors.join(", ")}
                      </div>
                    ))}
                  </div>
                )}
              </div>

              {duplicateCount > 0 &&
                duplicateHandling === "update" &&
                duplicateRecordsForUpdate.length > 0 && (
                  <div
                    style={{
                      marginTop: "16px",
                      padding: "12px",
                      background: "#eef6fd",
                      borderRadius: "4px",
                      border: "1px solid #0078d4",
                    }}
                  >
                    <div
                      style={{
                        fontWeight: 600,
                        color: "#0078d4",
                        marginBottom: "8px",
                      }}
                    >
                      Select duplicates to update:
                    </div>
                    <div
                      style={{
                        display: "flex",
                        flexDirection: "column",
                        gap: "6px",
                      }}
                    >
                      {duplicateRecordsForUpdate.map((r) => (
                        <div
                          key={r.row_number}
                          style={{
                            display: "flex",
                            alignItems: "center",
                            gap: "8px",
                            fontSize: "12px",
                          }}
                        >
                          <Checkbox
                            checked={updateIds.has(r.attendee_code)}
                            onChange={() => handleToggleUpdate(r.attendee_code)}
                          />
                          <div>
                            <div style={{ fontWeight: 600 }}>
                              {r.attendee_code}
                            </div>
                            <div
                              style={{ fontSize: "11px", color: "#605e5c" }}
                            >
                              {r.full_name}
                            </div>
                          </div>
                        </div>
                      ))}
                    </div>
                    <div
                      style={{
                        marginTop: "8px",
                        fontSize: "11px",
                        color: "#605e5c",
                      }}
                    >
                      Checking "Update" will overwrite existing attendee
                      records with CSV data.
                    </div>
                  </div>
                )}

              {invalidCount > 0 && (
                <div
                  style={{
                    marginTop: "16px",
                    padding: "12px",
                    background: "#fdecea",
                    borderRadius: "4px",
                  }}
                >
                  <div
                    style={{
                      fontWeight: 600,
                      color: "#c42b29",
                      marginBottom: "8px",
                    }}
                  >
                    Invalid records must be fixed before import.
                  </div>
                  {preview.invalid_records.map((r) => (
                    <div
                      key={r.row_number}
                      style={{ fontSize: "12px", marginTop: "4px" }}
                    >
                      Row {r.row_number}: {r.errors.join(", ")}
                    </div>
                  ))}
                </div>
              )}

              {importError && (
                <div
                  style={{
                    marginTop: "16px",
                    padding: "12px",
                    background: "#fdecea",
                    color: "#c42b29",
                    borderRadius: "4px",
                  }}
                >
                  {importError}
                </div>
              )}

              <div
                style={{
                  marginTop: "24px",
                  display: "flex",
                  justifyContent: "flex-end",
                  gap: "8px",
                }}
              >
                <Button
                  appearance="subtle"
                  onClick={() => {
                    setPreview(null);
                    setSelectedFilePath(null);
                    setFileName("");
                    setImportError(null);
                    setUpdateIds(new Set());
                    setDuplicateHandling("skip");
                  }}
                >
                  Cancel
                </Button>
                <Button
                  appearance="primary"
                  onClick={handleImport}
                  disabled={!canImport || importing || invalidCount > 0}
                >
                  {importing ? "Importing…" : "Confirm Import"}
                </Button>
              </div>
            </DialogContent>
            <DialogActions>
              {!preview && (
                <Button
                  appearance="subtle"
                  onClick={() => onOpenChange(false)}
                >
                  Close
                </Button>
              )}
            </DialogActions>
          </DialogBody>
        </DialogSurface>
      </Dialog>

      {exportError && (
        <div
          style={{
            position: "fixed",
            top: "20px",
            right: "20px",
            padding: "12px 24px",
            background: "#fdecea",
            color: "#c42b29",
            border: "1px solid #f1bab5",
            borderRadius: "4px",
            zIndex: 1000,
          }}
        >
          {exportError}
        </div>
      )}
    </>
  );
}
