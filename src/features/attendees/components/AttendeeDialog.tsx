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
import { type Attendee } from "../lib/attendeeModel";

interface AttendeeDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  attendee: Attendee | null;
  onSave: (attendee: Attendee) => void;
}

interface FormData {
  fullName: string;
  attendeeCode: string;
  email: string;
  phone: string;
  organisation: string;
  department: string;
}

export default function AttendeeDialog({
  open,
  onOpenChange,
  attendee,
  onSave,
}: AttendeeDialogProps) {
  const [formData, setFormData] = useState<FormData>({
    fullName: "",
    attendeeCode: "",
    email: "",
    phone: "",
    organisation: "",
    department: "",
  });

  const [errors, setErrors] = useState<Record<string, string>>({});

  const isEditMode = attendee !== null;

  const validate = useCallback((): boolean => {
    const newErrors: Record<string, string> = {};

    if (!formData.fullName.trim()) {
      newErrors.fullName = "Full name is required";
    }
    if (!formData.attendeeCode.trim()) {
      newErrors.attendeeCode = "Attendee ID is required";
    }

    setErrors(newErrors);
    return Object.keys(newErrors).length === 0;
  }, [formData]);

  useEffect(() => {
    if (attendee) {
      setFormData({
        fullName: attendee.fullName,
        attendeeCode: attendee.attendeeCode,
        email: attendee.email,
        phone: attendee.phone,
        organisation: attendee.organisation,
        department: attendee.department,
      });
    } else {
      setFormData({
        fullName: "",
        attendeeCode: "",
        email: "",
        phone: "",
        organisation: "",
        department: "",
      });
    }
    setErrors({});
  }, [attendee]);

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

    const savedAttendee: Attendee = {
      id: attendee ? attendee.id : "",
      attendeeCode: formData.attendeeCode.trim(),
      fullName: formData.fullName.trim(),
      email: formData.email.trim(),
      phone: formData.phone.trim(),
      organisation: formData.organisation.trim(),
      department: formData.department.trim(),
      status: isEditMode ? attendee!.status : "Active",
      registrationDate: isEditMode
        ? attendee!.registrationDate
        : new Date().toISOString().split("T")[0],
      createdAt: isEditMode ? attendee!.createdAt : new Date().toISOString(),
      updatedAt: isEditMode ? new Date().toISOString() : new Date().toISOString(),
    };

    onSave(savedAttendee);
    onOpenChange(false);
  }, [validate, formData, isEditMode, attendee, onSave, onOpenChange]);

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
              {isEditMode ? "Edit Attendee" : "Add Attendee"}
            </h2>
            <form
              onSubmit={(_ev) => {
                _ev.preventDefault();
                handleSave();
              }}
              style={{ display: "flex", flexDirection: "column", gap: "12px" }}
            >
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
                    Full name *
                  </label>
                  <Input
                    value={formData.fullName}
                    onChange={handleInputChange("fullName")}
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
                    Attendee ID *
                  </label>
                  <Input
                    value={formData.attendeeCode}
                    onChange={handleInputChange("attendeeCode")}
                  />
                </div>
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
                  Email
                </label>
                <Input
                  value={formData.email}
                  onChange={handleInputChange("email")}
                  placeholder="name@example.com"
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
                    Phone number
                  </label>
                  <Input
                    value={formData.phone}
                    onChange={handleInputChange("phone")}
                    placeholder="555-0000"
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
                    Organisation
                  </label>
                  <Input
                    value={formData.organisation}
                    onChange={handleInputChange("organisation")}
                  />
                </div>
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
                  Department / group
                </label>
                <Input
                  value={formData.department}
                  onChange={handleInputChange("department")}
                />
              </div>
            </form>
          </DialogBody>
          <DialogActions position="end">
            <Button appearance="subtle" onClick={handleCancel}>
              Cancel
            </Button>
            <Button appearance="primary" onClick={handleSave}>
              {isEditMode ? "Save changes" : "Add attendee"}
            </Button>
          </DialogActions>
        </DialogContent>
      </DialogSurface>
    </Dialog>
  );
}
