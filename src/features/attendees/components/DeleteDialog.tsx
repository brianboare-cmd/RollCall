import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogSurface,
  Button,
} from "@fluentui/react-components";
import { type Attendee } from "../lib/attendeeModel";

interface DeleteDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  attendee: Attendee | null;
  onConfirm: (id: string) => void;
}

export default function DeleteDialog({
  open,
  onOpenChange,
  attendee,
  onConfirm,
}: DeleteDialogProps) {
  const handleConfirm = (_ev: React.MouseEvent) => {
    if (attendee) {
      onConfirm(attendee.id);
    }
    onOpenChange(false);
  };

  const handleCancel = (_ev: React.MouseEvent) => {
    onOpenChange(false);
  };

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
                margin: "0 0 12px 0",
                fontSize: "18px",
                fontWeight: 600,
                color: "var(--rc-text-primary)",
              }}
            >
              Delete Attendee
            </h2>
            <p style={{ margin: 0, color: "var(--rc-text-secondary)" }}>
              Are you sure you want to delete{" "}
              <strong>{attendee?.attendeeCode} ({attendee?.fullName})</strong>?
              This action cannot be undone.
            </p>
          </DialogBody>
          <DialogActions position="end">
            <Button appearance="subtle" onClick={handleCancel}>
              Cancel
            </Button>
            <Button appearance="primary" onClick={handleConfirm}>
              Delete
            </Button>
          </DialogActions>
        </DialogContent>
      </DialogSurface>
    </Dialog>
  );
}
