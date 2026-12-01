import { useState, useCallback, useEffect } from "react";
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogSurface,
  Input,
  Button,
} from "@fluentui/react-components";
import { type Session } from "../lib/sessionModel";

interface SessionDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  session: Session | null;
  onSave: (session: Session) => void;
}

interface FormData {
  name: string;
  description: string;
  date: string;
  startTime: string;
  endTime: string;
  eligibleAttendeeIds: string;
  location: string;
}

export default function SessionDialog({
  open,
  onOpenChange,
  session,
  onSave,
}: SessionDialogProps) {
  const [formData, setFormData] = useState<FormData>({
    name: "",
    description: "",
    date: "",
    startTime: "",
    endTime: "",
    eligibleAttendeeIds: "",
    location: "",
  });

  const [errors, setErrors] = useState<Record<string, string>>({});

  const isEditMode = session !== null;

  const validate = useCallback((): boolean => {
    const newErrors: Record<string, string> = {};

    if (!formData.name.trim()) {
      newErrors.name = "Session name is required";
    }
    if (!formData.date.trim()) {
      newErrors.date = "Session date is required";
    }
    if (!formData.startTime.trim()) {
      newErrors.startTime = "Start time is required";
    }

    setErrors(newErrors);
    return Object.keys(newErrors).length === 0;
  }, [formData]);

  useEffect(() => {
    if (session) {
      setFormData({
        name: session.name,
        description: session.description,
        date: session.date,
        startTime: session.startTime,
        endTime: session.endTime ?? "",
        eligibleAttendeeIds: session.eligibleAttendeeIds.join(","),
        location: session.location,
      });
    } else {
      setFormData({
        name: "",
        description: "",
        date: "",
        startTime: "",
        endTime: "",
        eligibleAttendeeIds: "",
        location: "",
      });
    }
    setErrors({});
  }, [session]);

  const handleInputChange = useCallback(
    (field: keyof FormData) => (
      _ev: React.ChangeEvent<HTMLInputElement>,
      data: { value?: string }
    ) => {
      setFormData((prev) => ({ ...prev, [field]: data.value ?? "" }));
      if (errors[field]) {
        setErrors((prev) => {
          const next = { ...prev };
          delete next[field];
          return next;
        });
      }
    },
    [errors]
  );

  const handleSave = useCallback(() => {
    if (!validate()) return;

    const savedSession: Session = {
      id: session?.id ?? `SESS-${Date.now()}`,
      name: formData.name.trim(),
      description: formData.description.trim(),
      date: formData.date.trim(),
      startTime: formData.startTime.trim(),
      endTime: formData.endTime.trim() || null,
      eligibleAttendeeIds: formData.eligibleAttendeeIds
        .split(",")
        .map((id) => id.trim())
        .filter((id) => id.length > 0),
      location: formData.location.trim(),
      status: isEditMode ? session!.status : "Scheduled",
      createdAt: isEditMode ? session!.createdAt : new Date().toISOString().split("T")[0],
      updatedAt: isEditMode ? new Date().toISOString().split("T")[0] : null,
    };

    onSave(savedSession);
    onOpenChange(false);
  }, [validate, formData, isEditMode, session, onSave, onOpenChange]);

  const handleCancel = useCallback(() => {
    onOpenChange(false);
  }, [onOpenChange]);

  return (
    <Dialog
      open={open}
      onOpenChange={(_ev, data) => onOpenChange(data.open)}
      modalType="modal"
    >
      <DialogSurface>
        <DialogContent>
          <DialogBody>
            <h2
              style={{
                margin: "0 0 16px 0",
                fontSize: "20px",
                fontWeight: 600,
                color: "var(--rc-text-primary)",
              }}
            >
              {isEditMode ? "Edit Session" : "Create Session"}
            </h2>
            <form
              onSubmit={(_ev) => {
                _ev.preventDefault();
                handleSave();
              }}
              style={{ display: "flex", flexDirection: "column", gap: "12px" }}
            >
              <div
                style={{ display: "flex", flexDirection: "column", gap: "6px" }}
              >
                <label
                  style={{
                    fontSize: "12px",
                    fontWeight: 500,
                    color: "var(--rc-text-secondary)",
                  }}
                >
                  Session name *
                </label>
                <Input
                  value={formData.name}
                  onChange={handleInputChange("name")}
                />
                {errors.name && (
                  <span
                    style={{
                      fontSize: "11px",
                      color: "var(--rc-text-disabled)",
                    }}
                  >
                    {errors.name}
                  </span>
                )}
              </div>
              <div
                style={{ display: "flex", flexDirection: "column", gap: "6px" }}
              >
                <label
                  style={{
                    fontSize: "12px",
                    fontWeight: 500,
                    color: "var(--rc-text-secondary)",
                  }}
                >
                  Description
                </label>
                <Input
                  value={formData.description}
                  onChange={handleInputChange("description")}
                  placeholder="Optional session description"
                />
              </div>
              <div
                style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "12px" }}
              >
                <div
                  style={{ display: "flex", flexDirection: "column", gap: "6px" }}
                >
                  <label
                    style={{
                      fontSize: "12px",
                      fontWeight: 500,
                      color: "var(--rc-text-secondary)",
                    }}
                  >
                    Session date *
                  </label>
                  <Input
                    value={formData.date}
                    onChange={handleInputChange("date")}
                    type="date"
                  />
                  {errors.date && (
                    <span
                      style={{
                        fontSize: "11px",
                        color: "var(--rc-text-disabled)",
                      }}
                    >
                      {errors.date}
                    </span>
                  )}
                </div>
                <div
                  style={{ display: "flex", flexDirection: "column", gap: "6px" }}
                >
                  <label
                    style={{
                      fontSize: "12px",
                      fontWeight: 500,
                      color: "var(--rc-text-secondary)",
                    }}
                  >
                    Start time *
                  </label>
                  <Input
                    value={formData.startTime}
                    onChange={handleInputChange("startTime")}
                    type="time"
                  />
                  {errors.startTime && (
                    <span
                      style={{
                        fontSize: "11px",
                        color: "var(--rc-text-disabled)",
                      }}
                    >
                      {errors.startTime}
                    </span>
                  )}
                </div>
                <div
                  style={{ display: "flex", flexDirection: "column", gap: "6px" }}
                >
                  <label
                    style={{
                      fontSize: "12px",
                      fontWeight: 500,
                      color: "var(--rc-text-secondary)",
                    }}
                  >
                    End time
                  </label>
                  <Input
                    value={formData.endTime}
                    onChange={handleInputChange("endTime")}
                    type="time"
                  />
                </div>
                <div
                  style={{ display: "flex", flexDirection: "column", gap: "6px" }}
                >
                  <label
                    style={{
                      fontSize: "12px",
                      fontWeight: 500,
                      color: "var(--rc-text-secondary)",
                    }}
                  >
                    Location
                  </label>
                  <Input
                    value={formData.location}
                    onChange={handleInputChange("location")}
                    placeholder="Optional location"
                  />
                </div>
                <div
                  style={{ display: "flex", flexDirection: "column", gap: "6px" }}
                >
                  <label
                    style={{
                      fontSize: "12px",
                      fontWeight: 500,
                      color: "var(--rc-text-secondary)",
                    }}
                  >
                    Eligible attendee IDs
                  </label>
                  <Input
                    value={formData.eligibleAttendeeIds}
                    onChange={handleInputChange("eligibleAttendeeIds")}
                    placeholder="ATT-1001, ATT-1002, ..."
                  />
                </div>
              </div>
            </form>
          </DialogBody>
          <DialogActions position="end">
            <Button appearance="subtle" onClick={handleCancel}>
              Cancel
            </Button>
            <Button appearance="primary" onClick={handleSave}>
              {isEditMode ? "Save changes" : "Create session"}
            </Button>
          </DialogActions>
        </DialogContent>
      </DialogSurface>
    </Dialog>
  );
}
