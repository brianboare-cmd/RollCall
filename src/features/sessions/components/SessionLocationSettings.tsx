import { useEffect, useMemo, useState, type FormEvent } from "react";
import { Button, Field, Input, Spinner, Switch } from "@fluentui/react-components";
import { LocationRegular } from "@fluentui/react-icons";
import { invoke } from "@tauri-apps/api/core";
import { useDesktopLocation } from "../../../lib/desktopLocation";

import type { SessionLocation } from "../lib/sessionService";

interface VenueDraft {
  enabled: boolean;
  latitude: string;
  longitude: string;
  radius: string;
}

const emptyVenue: VenueDraft = { enabled: false, latitude: "", longitude: "", radius: "" };

export function locationFromDraft(draft: VenueDraft): SessionLocation | null {
  if (!draft.enabled) return null;

  if (!draft.latitude || !draft.longitude) {
    throw new Error("Refresh desktop location at the venue to enable the attendance radius.");
  }
  const latitude = Number(draft.latitude);
  const longitude = Number(draft.longitude);
  const radius_meters = Number(draft.radius);
  if (!Number.isFinite(latitude) || latitude < -90 || latitude > 90) {
    throw new Error("Windows returned an invalid venue location. Refresh the desktop location and try again.");
  }
  if (!Number.isFinite(longitude) || longitude < -180 || longitude > 180) {
    throw new Error("Windows returned an invalid venue location. Refresh the desktop location and try again.");
  }
  if (!Number.isFinite(radius_meters) || radius_meters <= 0) {
    throw new Error("Enter a radius greater than zero metres.");
  }
  return { latitude, longitude, radius_meters };
}

export function useSessionVenue(sessionId?: string) {
  const [entered, setDraft] = useState(emptyVenue);
  const [coordinatesEdited, setCoordinatesEdited] = useState(false);
  const desktop = useDesktopLocation();
  const [saved, setSaved] = useState<SessionLocation | null | undefined>(() => sessionId ? undefined : null);
  const [loadError, setLoadError] = useState("");
  const [attempt, setAttempt] = useState(0);
  const [capturing, setCapturing] = useState(false);
  const [capturedAccuracy, setCapturedAccuracy] = useState<number | null>(null);
  const [captureError, setCaptureError] = useState("");

  useEffect(() => {
    if (!sessionId) return;
    let current = true;
    invoke<SessionLocation | null>("get_session_location", { sessionId })
      .then((location) => {
        if (!current) return;
        setSaved(location);
        setCoordinatesEdited(false);
        setCapturedAccuracy(null);
        setDraft(location ? {
          enabled: true,
          latitude: String(location.latitude),
          longitude: String(location.longitude),
          radius: String(location.radius_meters),
        } : emptyVenue);
      })
      .catch((reason) => { if (current) setLoadError(String(reason)); });
    return () => { current = false; };
  }, [sessionId, attempt]);

  const automaticFix = saved === null && !coordinatesEdited && desktop.state.status === "ready" ? desktop.state.fix : undefined;
  const draft = useMemo(() => automaticFix ? {
    ...entered, latitude: String(automaticFix.latitude), longitude: String(automaticFix.longitude),
  } : entered, [entered, automaticFix]);
  const accuracy = automaticFix?.accuracy_meters ?? capturedAccuracy;

  function change(values: Partial<VenueDraft>) {
    setDraft({ ...draft, ...values });
    if (values.latitude !== undefined || values.longitude !== undefined) {
      setCoordinatesEdited(true);
      setCapturedAccuracy(null);
      setCaptureError("");
    }
  }

  async function captureLocation() {
    setCapturing(true);
    setCaptureError("");
    try {
      const fix = await desktop.refresh();
      change({ latitude: String(fix.latitude), longitude: String(fix.longitude) });
      setCapturedAccuracy(fix.accuracy_meters);
    } catch (reason) {
      setCaptureError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setCapturing(false);
    }
  }

  function retryLoad() {
    setLoadError("");
    setAttempt((value) => value + 1);
  }

  return { draft, saved, setSaved, loadError, capturing, accuracy, automaticFix, desktopState: desktop.state, captureError, change, captureLocation, retryLoad };
}

export function VenueLocationFields({ venue, disabled }: {
  venue: ReturnType<typeof useSessionVenue>;
  disabled: boolean;
}) {
  if (venue.loadError) return <div className="session-venue-load">
    <p role="alert">Could not load the saved attendance radius. {venue.loadError}</p>
    <Button type="button" size="small" onClick={venue.retryLoad}>Try again</Button>
  </div>;
  if (venue.saved === undefined) return <Spinner size="tiny" label="Loading attendance radius" />;

  const { draft } = venue;
  const editingDisabled = disabled || venue.capturing;
  return <>
    <Switch checked={draft.enabled} disabled={editingDisabled} label="Require phone location"
      onChange={(_, data) => venue.change({ enabled: data.checked })} />
    <p className="session-venue-note">{draft.enabled
      ? "Use the desktop location as the venue. QR check-ins must be within the radius. Manual check-ins stay available."
      : "QR check-ins will not require a phone location."}</p>
    {draft.enabled && <>
      <div className="attendance-location-fields">
        <Field label="Radius (metres)" required>
          <Input type="number" step="any" disabled={editingDisabled} value={draft.radius}
            onChange={(_, data) => venue.change({ radius: data.value })} />
        </Field>
      </div>
      <Button type="button" size="small" appearance="outline" icon={<LocationRegular />} disabled={editingDisabled}
        onClick={() => void venue.captureLocation()}>
        {venue.capturing ? "Finding desktop location..." : "Refresh desktop location"}
      </Button>
      {venue.accuracy !== null && <p className="session-venue-note" role="status">
        Windows location ready. Estimated accuracy {Math.ceil(venue.accuracy)} m.
      </p>}
      {venue.saved && venue.accuracy === null && !venue.captureError &&
        <p className="session-venue-note">Using the saved venue location.</p>}
      {!venue.saved && venue.accuracy === null && venue.desktopState.status === "locating" &&
        <p className="session-venue-note" role="status">Finding the desktop location.</p>}
      {!venue.saved && !venue.captureError && venue.accuracy === null && venue.desktopState.status === "unavailable" &&
        <p className="session-venue-note" role="status">Windows location unavailable. Refresh after checking location access.</p>}
      {venue.captureError && <p role="alert">{venue.captureError}</p>}
    </>}
  </>;
}

export default function SessionLocationSettings({ sessionId }: { sessionId: string }) {
  const venue = useSessionVenue(sessionId);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  const [notice, setNotice] = useState("");

  async function save(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (venue.saved === undefined || venue.capturing || saving) return;
    setSaving(true);
    setError("");
    setNotice("");
    try {
      const location = locationFromDraft(venue.draft);
      await invoke("save_session_location", { sessionId, location });
      venue.setSaved(location);
      setNotice(location ? "Attendance radius saved." : "Phone location requirement turned off.");
    } catch (reason) {
      setError(reason instanceof Error ? reason.message : String(reason));
    } finally {
      setSaving(false);
    }
  }

  return (
    <details className="session-venue-panel">
      <summary>Attendance radius <span>{venue.saved ? venue.saved.radius_meters + " m" : venue.saved === null ? "Off" : ""}</span></summary>
      <form onSubmit={save} noValidate aria-label="Attendance radius">
        <VenueLocationFields venue={venue} disabled={saving} />
        {venue.saved !== undefined && <div className="session-venue-actions">
          <Button type="submit" appearance="primary" disabled={saving || venue.capturing}>{saving ? "Saving..." : "Save attendance radius"}</Button>
        </div>}
        {error && <p role="alert">{error}</p>}
        {notice && <p role="status">{notice}</p>}
      </form>
    </details>
  );
}

