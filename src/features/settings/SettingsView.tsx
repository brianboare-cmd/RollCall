import { useEffect, useState } from "react";
import { Button } from "@fluentui/react-components";
import { invoke } from "@tauri-apps/api/core";
import { useDesktopLocation } from "../../lib/desktopLocation";
import AppearanceSettings, { type AppearanceProps } from "./AppearanceSettings";
import "./Settings.css";

interface DatabaseStatus { initialized: boolean; version: number; path: string }

export default function SettingsView(appearanceProps: AppearanceProps) {
  const [database, setDatabase] = useState<DatabaseStatus>();
  const [workstation, setWorkstation] = useState("");
  const [error, setError] = useState("");
  const { state: location, refresh } = useDesktopLocation();

  useEffect(() => {
    let current = true;
    invoke<DatabaseStatus>("database_status").then((value) => {
      if (current) setDatabase(value);
    }).catch((reason) => { if (current) setError(String(reason)); });
    invoke<{ workstation_id: string }>("get_workstation_identity").then((identity) => {
      if (current) setWorkstation(identity.workstation_id);
    }).catch((reason) => { if (current) setError(String(reason)); });
    return () => { current = false; };
  }, []);

  return <div className="settings-page">
    <header className="desktop-heading"><h1>Settings</h1></header>
    {error && <p role="alert">{error}</p>}
    <AppearanceSettings {...appearanceProps} />
    <section className="settings-card" aria-labelledby="settings-local">
      <header><h2 id="settings-local">Workstation and local data</h2></header>
      <dl className="settings-data">
      <dt>Workstation ID</dt><dd>{workstation || "Unavailable"}</dd>
      <dt>Database</dt><dd>{database ? database.initialized && database.version > 0 ? `Ready (schema ${database.version})` : "Unavailable" : "Checking..."}</dd>
      {database && <><dt>Database location</dt><dd style={{ overflowWrap: "anywhere" }}>{database.path}</dd></>}
      </dl>
    </section>
    <section className="settings-card" aria-labelledby="settings-location">
      <header><h2 id="settings-location">Windows location</h2></header>
      <p>RollCall uses the desktop location at launch to prefill new session venues.</p>
      <Button disabled={location.status === "locating"} onClick={() => void refresh().catch(() => {})}>
        {location.status === "locating" ? "Checking location..." : "Refresh location"}
      </Button>
      {location.status === "ready" && <p role="status">Windows location is available. Estimated accuracy {Math.ceil(location.fix.accuracy_meters)} m.</p>}
      {location.status === "unavailable" && <p role="status">{location.reason}</p>}
    </section>
  </div>;
}
