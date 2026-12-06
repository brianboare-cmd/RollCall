import { useState, useCallback, useEffect, useMemo } from "react";
import {
  Dialog,
  DialogActions,
  DialogBody,
  DialogContent,
  DialogSurface,
  Button,
} from "@fluentui/react-components";
import {
  EditRegular,
  DeleteRegular,
  QrCodeRegular,
  InfoRegular,
  WarningRegular,
} from "@fluentui/react-icons";
import { type Attendee } from "../lib/attendeeModel";
import {
  generateEnrollmentToken,
  listAttendeeDevices,
  revokeDevice,
  replaceDevice,
  type EnrollmentTokenResponse,
  type AttendeeDevice,
} from "../lib/attendeeService";

interface DeviceDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  attendee: Attendee | null;
}

const ENROLLMENT_COUNTDOWN_SECONDS = 300; // 5 minutes

export default function DeviceDialog({
  open,
  onOpenChange,
  attendee,
}: DeviceDialogProps) {
  const [devices, setDevices] = useState<AttendeeDevice[]>([]);
  const [enrollmentToken, setEnrollmentToken] =
    useState<EnrollmentTokenResponse | null>(null);
  const [countdownSeconds, setCountdownSeconds] = useState<number>(
    ENROLLMENT_COUNTDOWN_SECONDS
  );
  const [countdownActive, setCountdownActive] = useState<boolean>(false);
  const [countdownStartTime, setCountdownStartTime] = useState<number | null>(
    null
  );
  const [loading, setLoading] = useState<boolean>(false);
  const [error, setError] = useState<string | null>(null);
  const [info, setInfo] = useState<string | null>(null);
  const [deviceToRevoke, setDeviceToRevoke] = useState<AttendeeDevice | null>(
    null
  );
  const [deviceToReplace, setDeviceToReplace] = useState<AttendeeDevice | null>(
    null
  );
  const [showReplaceConfirm, setShowReplaceConfirm] = useState<boolean>(false);
  const [showRevokeConfirm, setShowRevokeConfirm] = useState<boolean>(false);

  const activeDevice = useMemo(
    () => devices.find((d) => d.is_active),
    [devices]
  );

  const loadDevices = useCallback(async () => {
    if (!attendee) return;
    try {
      setLoading(true);
      const data = await listAttendeeDevices(attendee.id);
      setDevices(data);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to load devices"
      );
    } finally {
      setLoading(false);
    }
  }, [attendee]);

  useEffect(() => {
    if (open && attendee) {
      loadDevices();
      setEnrollmentToken(null);
      setCountdownSeconds(ENROLLMENT_COUNTDOWN_SECONDS);
      setCountdownActive(false);
      setCountdownStartTime(null);
      setError(null);
      setInfo(null);
    }
  }, [open, attendee, loadDevices]);

  // Countdown timer
  useEffect(() => {
    if (!countdownActive || countdownSeconds <= 0 || !countdownStartTime) {
      return;
    }

    const interval = setInterval(() => {
      const elapsed = Math.floor(
        (Date.now() - countdownStartTime) / 1000
      );
      const remaining = Math.max(
        0,
        ENROLLMENT_COUNTDOWN_SECONDS - elapsed
      );
      setCountdownSeconds(remaining);
      if (remaining <= 0) {
        setCountdownActive(false);
      }
    }, 1000);

    return () => clearInterval(interval);
  }, [countdownActive, countdownSeconds, countdownStartTime]);

  const handleGenerateToken = useCallback(async () => {
    if (!attendee) return;
    try {
      setLoading(true);
      setError(null);
      const token = await generateEnrollmentToken(attendee.id);
      setEnrollmentToken(token);
      setCountdownSeconds(token.ttl_seconds);
      setCountdownStartTime(Date.now());
      setCountdownActive(true);
      setInfo(
        "Enrollment QR generated. Share this QR with the attendee's mobile device. " +
          "Awaiting Android application enrollment."
      );
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to generate enrollment token"
      );
    } finally {
      setLoading(false);
    }
  }, [attendee]);

  const handleRevokeConfirm = useCallback(async () => {
    if (!deviceToRevoke) return;
    try {
      setLoading(true);
      setError(null);
      await revokeDevice(deviceToRevoke.device_id, "Revoked from device management dialog");
      setInfo("Device revoked successfully.");
      await loadDevices();
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to revoke device"
      );
    } finally {
      setLoading(false);
      setShowRevokeConfirm(false);
      setDeviceToRevoke(null);
    }
  }, [deviceToRevoke, loadDevices]);

  const handleReplaceConfirm = useCallback(async () => {
    if (!deviceToReplace || !enrollmentToken) return;
    try {
      setLoading(true);
      setError(null);
      const request = {
        enrollment_token: enrollmentToken.token,
        device_public_key: "",
        device_name: "Replacement Device",
        proof_signature: "",
        proof_message: "",
      };
      await replaceDevice(deviceToReplace.device_id, request);
      setInfo("Device replacement initiated. Awaiting Android application enrollment.");
      await loadDevices();
    } catch (err) {
      setError(
        err instanceof Error ? err.message : "Failed to replace device"
      );
    } finally {
      setLoading(false);
      setShowReplaceConfirm(false);
      setDeviceToReplace(null);
    }
  }, [deviceToReplace, enrollmentToken, loadDevices]);

  const formatDate = (dateStr: string | null): string => {
    if (!dateStr) return "—";
    try {
      return new Date(dateStr).toLocaleString();
    } catch {
      return dateStr;
    }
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
            <div style={{ paddingBottom: 16 }}>
              <h2 style={{ margin: "0 0 8px 0", fontSize: "18px", fontWeight: 600, color: "var(--rc-text-primary)" }}>
                Device Management: {attendee?.fullName}
              </h2>
              <p style={{ margin: 0, color: "var(--rc-text-secondary)", fontSize: "14px" }}>
                Attendee Code: {attendee?.attendeeCode}
              </p>
            </div>

            <div style={{ borderTop: "1px solid var(--rc-fill-gray)", paddingTop: 12, paddingBottom: 12 }}>
              <p style={{ margin: "0 0 8px 0", fontSize: "14px", fontWeight: 600, color: "var(--rc-text-primary)" }}>
                Device Registration Status
              </p>
              {activeDevice ? (
                <div style={{ display: "flex", alignItems: "center", gap: 8, color: "var(--rc-text-success)" }}>
                  <EditRegular style={{ fontSize: 16 }} />
                  <span style={{ fontWeight: 600 }}>Registered</span>
                </div>
              ) : (
                <div style={{ display: "flex", alignItems: "center", gap: 8, color: "var(--rc-text-warning)" }}>
                  <InfoRegular style={{ fontSize: 16 }} />
                  <span style={{ fontWeight: 600 }}>Not registered</span>
                </div>
              )}
            </div>

            {activeDevice && (
              <div style={{ borderTop: "1px solid var(--rc-fill-gray)", paddingTop: 12, paddingBottom: 12 }}>
                <p style={{ margin: "0 0 8px 0", fontSize: "14px", fontWeight: 600, color: "var(--rc-text-primary)" }}>
                  Registered Device Details
                </p>
                <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: 8, fontSize: "13px" }}>
                  <div><strong>Device ID:</strong> {activeDevice.device_id}</div>
                  <div><strong>Device Name:</strong> {activeDevice.device_name ?? "Unnamed"}</div>
                  <div><strong>Workstation:</strong> {activeDevice.workstation_id}</div>
                  <div><strong>Public Key:</strong> {activeDevice.device_public_key}</div>
                  <div><strong>Registered At:</strong> {formatDate(activeDevice.registered_at)}</div>
                  <div><strong>Last Seen:</strong> {formatDate(activeDevice.last_seen_at)}</div>
                  <div><strong>Status:</strong> {activeDevice.is_active ? "Active" : "Revoked"}</div>
                  {activeDevice.revoked_at && (
                    <div><strong>Revoked At:</strong> {formatDate(activeDevice.revoked_at)}</div>
                  )}
                  {activeDevice.revocation_reason && (
                    <div><strong>Revocation Reason:</strong> {activeDevice.revocation_reason}</div>
                  )}
                </div>
              </div>
            )}

            <div style={{ borderTop: "1px solid var(--rc-fill-gray)", paddingTop: 12, paddingBottom: 12 }}>
              <p style={{ margin: "0 0 8px 0", fontSize: "14px", fontWeight: 600, color: "var(--rc-text-primary)" }}>
                Mobile Enrollment
              </p>
              <p style={{ margin: "0 0 12px 0", fontSize: "12px", color: "var(--rc-text-secondary)" }}>
                <InfoRegular style={{ fontSize: 14, marginRight: 6 }} />
                Mobile enrollment awaits the RollCall Android application.
              </p>

              {enrollmentToken && countdownActive && countdownSeconds > 0 ? (
                <div style={{ display: "flex", alignItems: "center", gap: 12, padding: 12, backgroundColor: "var(--rc-fill-neutral-light)", borderRadius: 4 }}>
                  <QrCodeRegular style={{ fontSize: 32 }} />
                  <div>
                    <div style={{ fontWeight: 600, fontSize: "14px" }}>Enrollment QR Generated</div>
                    <div style={{ fontSize: "12px", color: "var(--rc-text-secondary)" }}>
                      Token: {enrollmentToken.token}
                    </div>
                    <div style={{ fontSize: "12px", color: "var(--rc-text-secondary)" }}>
                      Expires in {countdownSeconds}s
                    </div>
                  </div>
                </div>
              ) : null}

              <Button
                icon={<QrCodeRegular />}
                appearance="primary"
                title="Generate enrollment QR"
                onClick={handleGenerateToken}
                disabled={loading || countdownActive}
              >
                {countdownActive ? "Token Active..." : "Generate Enrollment QR"}
              </Button>

              {info && (
                <div style={{ marginTop: 12, padding: 12, backgroundColor: "var(--rc-fill-neutral-light)", borderRadius: 4, display: "flex", alignItems: "flex-start", gap: 8 }}>
                  <InfoRegular style={{ fontSize: 16, marginTop: 2 }} />
                  <span style={{ fontSize: "13px" }}>{info}</span>
                </div>
              )}
            </div>

            {activeDevice && (
              <div style={{ borderTop: "1px solid var(--rc-fill-gray)", paddingTop: 12, paddingBottom: 12 }}>
                <p style={{ margin: "0 0 8px 0", fontSize: "14px", fontWeight: 600, color: "var(--rc-text-primary)" }}>
                  Device Actions
                </p>
                <div style={{ display: "flex", gap: 8 }}>
                  <Button
                    icon={<EditRegular />}
                    appearance="subtle"
                    title="Replace device"
                    onClick={() => {
                      setDeviceToReplace(activeDevice ?? undefined);
                      setShowReplaceConfirm(true);
                    }}
                    disabled={loading}
                  >
                    Replace Device
                  </Button>
                  <Button
                    icon={<DeleteRegular />}
                    appearance="subtle"
                    color="error"
                    title="Revoke device"
                    onClick={() => {
                      setDeviceToRevoke(activeDevice ?? undefined);
                      setShowRevokeConfirm(true);
                    }}
                    disabled={loading}
                  >
                    Revoke Device
                  </Button>
                </div>
              </div>
            )}

            {error && (
              <div style={{ marginTop: 12, padding: 12, backgroundColor: "var(--rc-status-error-surface)", color: "var(--rc-status-error)", border: "1px solid var(--rc-status-error-border)", borderRadius: 4 }}>
                <WarningRegular style={{ marginRight: 8, marginTop: 2 }} />
                {error}
              </div>
            )}
          </DialogBody>
          <DialogActions position="end">
            {showRevokeConfirm && deviceToRevoke ? (
              <>
                <Button appearance="subtle" onClick={() => {
                  setShowRevokeConfirm(false);
                  setDeviceToRevoke(null);
                }}>
                  Cancel
                </Button>
                <Button appearance="primary" onClick={handleRevokeConfirm} disabled={loading}>
                  {loading ? "Revoking..." : "Confirm Revoke"}
                </Button>
              </>
            ) : showReplaceConfirm && deviceToReplace ? (
              <>
                <Button appearance="subtle" onClick={() => {
                  setShowReplaceConfirm(false);
                  setDeviceToReplace(null);
                }}>
                  Cancel
                </Button>
                <Button appearance="primary" onClick={handleReplaceConfirm} disabled={loading || !enrollmentToken}>
                  {loading ? "Replacing..." : "Confirm Replace"}
                </Button>
              </>
            ) : (
              <Button appearance="primary" onClick={() => onOpenChange(false)}>
                Close
              </Button>
            )}
          </DialogActions>
        </DialogContent>
      </DialogSurface>
    </Dialog>
  );
}
