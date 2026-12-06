import { useLayoutEffect, useMemo, useState } from "react";
import { FluentProvider } from "@fluentui/react-components";
import Shell from "./app/Shell";
import { accentValues, createAppearanceTheme, readAppearance, saveAppearance } from "./lib/appearance";
import { DesktopLocationProvider } from "./lib/desktopLocation";
import { NavigationProvider } from "./lib/navigationContext";

export default function App() {
  const [appearance, setAppearance] = useState(readAppearance);
  const theme = useMemo(() => createAppearanceTheme(appearance), [appearance]);

  useLayoutEffect(() => {
    const root = document.documentElement;
    const accent = accentValues(appearance);
    root.dataset.colorMode = appearance.mode;
    root.style.setProperty("--rc-accent", accent.foreground);
    root.style.setProperty("--rc-icon", accent.icon);
    root.style.setProperty("--rc-accent-fill", accent.fill);
    root.style.setProperty("--rc-accent-hover", accent.hover);
    root.style.setProperty("--rc-accent-pressed", accent.pressed);
    saveAppearance(appearance);
  }, [appearance]);

  return (
    <FluentProvider theme={theme}>
      <NavigationProvider>
        <DesktopLocationProvider>
          <Shell appearance={appearance} onAppearanceChange={setAppearance} />
        </DesktopLocationProvider>
      </NavigationProvider>
    </FluentProvider>
  );
}

