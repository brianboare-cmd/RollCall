import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogSurface,
  Button,
} from "@fluentui/react-components";
import { type Session } from "../lib/sessionModel";

interface SessionConfirmDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  session: Session | null;
  action: "complete" | "cancel";
  onConfirm: (sessionId: string) => void;
}

export default function SessionConfirmDialog({
  open,
  onOpenChange,
  session,
  action,
  onConfirm,
}: SessionConfirmDialogProps) {
  const handleConfirm = (_ev: React.MouseEvent) => {
    if (session) {
      onConfirm(session.id);
    }
    onOpenChange(false);
  };

  const handleCancel = (_ev: React.MouseEvent) => {
    onOpenChange(false);
  };

  const actionVerb = action === "complete" ? "complete" : "cancel";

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
              {action.charAt(0).toUpperCase() + action.slice(1)} Session
            </h2>
            <p style={{ margin: 0, color: "var(--rc-text-secondary)" }}>
              Are you sure you want to {actionVerb} session
              <strong>{session?.name}</strong>? This action cannot be undone.
            </p>
          </DialogBody>
          <DialogActions position="end">
            <Button appearance="subtle" onClick={handleCancel}>
              Cancel
            </Button>
            <Button appearance="primary" onClick={handleConfirm}>
              {action.charAt(0).toUpperCase() + action.slice(1)}
            </Button>
          </DialogActions>
        </DialogContent>
      </DialogSurface>
    </Dialog>
  );
}
