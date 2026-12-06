import { createContext, useCallback, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

interface DesktopLocation {
  latitude: number;
  longitude: number;
  accuracy_meters: number;
}

type DesktopLocationState =
  | { status: "waiting" | "locating" }
  | { status: "ready"; fix: DesktopLocation }
  | { status: "unavailable"; reason: string };

interface DesktopLocationContext {
  state: DesktopLocationState;
  refresh: () => Promise<DesktopLocation>;
}

const LocationContext = createContext<DesktopLocationContext | null>(null);

export function DesktopLocationProvider({ children }: { children: ReactNode }) {
  const [state, setState] = useState<DesktopLocationState>({ status: "waiting" });
  const inFlight = useRef<Promise<DesktopLocation> | null>(null);
  const requested = useRef(false);

  const refresh = useCallback(() => {
    if (inFlight.current) return inFlight.current;

    setState({ status: "locating" });
    const lookup = invoke<DesktopLocation>("get_desktop_location").then((fix) => {
      setState({ status: "ready", fix });
      return fix;
    }).catch((reason: unknown) => {
      setState({ status: "unavailable", reason: reason instanceof Error ? reason.message : String(reason) });
      throw reason;
    }).finally(() => { inFlight.current = null; });
    inFlight.current = lookup;
    return lookup;
  }, []);

  useEffect(() => {
    let active = true;
    function onFocus() {
      if (!active || requested.current) return;
      requested.current = true;
      window.removeEventListener("focus", onFocus);
      void refresh().catch(() => {});
    }

    // Windows needs the foreground window when asking for location access.
    window.addEventListener("focus", onFocus);
    if (document.hasFocus()) {
      onFocus();
    } else {
      try {
        void getCurrentWindow().isFocused().then((focused) => {
          if (focused) onFocus();
        }).catch(() => {});
      } catch {
        // Standalone UI previews may have no native window.
      }
    }
    return () => {
      active = false;
      window.removeEventListener("focus", onFocus);
    };
  }, [refresh]);

  return <LocationContext.Provider value={{ state, refresh }}>{children}</LocationContext.Provider>;
}

export function useDesktopLocation() {
  const location = useContext(LocationContext);
  if (!location) throw new Error("Desktop location is unavailable outside the desktop app.");
  return location;
}

