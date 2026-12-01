import { FluentProvider, createLightTheme } from "@fluentui/react-components";
import Shell from "./app/Shell";
import { NavigationProvider } from "./lib/navigationContext";

const brandLevels = [
  10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 120, 130, 140, 150, 160,
] as const;
const brand = Object.fromEntries(
  brandLevels.map((level) => [level, "#0078d4"] as [number, string])
) as Record<(typeof brandLevels)[number], string>;
const theme = createLightTheme(brand);

function App() {
  return (
    <FluentProvider theme={theme}>
      <NavigationProvider>
        <Shell />
      </NavigationProvider>
    </FluentProvider>
  );
}

export default App;
