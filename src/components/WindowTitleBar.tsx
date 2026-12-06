import { useEffect, useState } from "react";
import { getCurrentWindow, type Window } from "@tauri-apps/api/window";
import {
  DismissRegular, PanelLeftContractRegular, PanelLeftExpandRegular,
  SquareRegular, SubtractRegular, SquareMultipleRegular,
} from "@fluentui/react-icons";

interface WindowTitleBarProps {
  sidebarOpen: boolean;
  onToggleSidebar?: () => void;
}

export default function WindowTitleBar({ sidebarOpen, onToggleSidebar }: WindowTitleBarProps) {
  const [maximized, setMaximized] = useState(false);
  const [error, setError] = useState(false);
  const sidebarLabel = sidebarOpen ? "Collapse sidebar" : "Expand sidebar";
  const maximizeLabel = maximized ? "Restore window" : "Maximize window";

  useEffect(() => {
    let mounted = true;
    let stopListening: (() => void) | undefined;
    try {
      const appWindow = getCurrentWindow();
      const readSize = () => {
        void appWindow.isMaximized().then((value) => {
          if (mounted) setMaximized(value);
        }).catch(() => {});
      };
      readSize();
      void appWindow.onResized(readSize).then((unlisten) => {
        if (mounted) stopListening = unlisten;
        else unlisten();
      }).catch(() => {});
    } catch {
      // Standalone UI previews have no native window.
    }
    return () => {
      mounted = false;
      stopListening?.();
    };
  }, []);

  async function run(action: (window: Window) => Promise<void>) {
    try {
      setError(false);
      await action(getCurrentWindow());
    } catch {
      setError(true);
    }
  }

  return (
    <header className="rollcall-titlebar" aria-label="Window controls">
      {onToggleSidebar && (
        <button type="button" className="rollcall-sidebar-toggle" title={sidebarLabel} aria-label={sidebarLabel}
          aria-expanded={sidebarOpen} aria-controls="rollcall-sidebar" onClick={onToggleSidebar}>
          {sidebarOpen ? <PanelLeftContractRegular /> : <PanelLeftExpandRegular />}
        </button>
      )}
      <div className="rollcall-titlebar-drag" data-tauri-drag-region />
      {error && <span role="status" className="rollcall-window-error">Window control unavailable</span>}
      <button type="button" className="rollcall-caption-button" title="Minimize window" aria-label="Minimize window"
        onClick={() => void run((window) => window.minimize())}><SubtractRegular /></button>
      <button type="button" className="rollcall-caption-button" title={maximizeLabel} aria-label={maximizeLabel}
        onClick={() => void run(async (window) => { await window.toggleMaximize(); setMaximized(await window.isMaximized()); })}>
        {maximized ? <SquareMultipleRegular /> : <SquareRegular />}
      </button>
      <button type="button" className="rollcall-caption-button rollcall-caption-close" title="Close window" aria-label="Close window"
        onClick={() => void run((window) => window.close())}><DismissRegular /></button>
    </header>
  );
}

