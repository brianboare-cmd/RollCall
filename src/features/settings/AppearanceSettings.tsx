import { Button, Dropdown, Option } from "@fluentui/react-components";
import { ColorRegular, PaintBrushRegular, WeatherSunnyRegular } from "@fluentui/react-icons";
import { appearanceColors, defaultAppearance, type AppearanceColor, type AppearancePreferences } from "../../lib/appearance";

export interface AppearanceProps {
  appearance: AppearancePreferences;
  onAppearanceChange: (appearance: AppearancePreferences) => void;
}

interface ColorPickerProps {
  id: string;
  color: AppearanceColor;
  onSelect: (color: AppearanceColor) => void;
  useDarkSwatch?: boolean;
}

const colorOptions = Object.entries(appearanceColors) as [AppearanceColor, (typeof appearanceColors)[AppearanceColor]][];

function ColorPicker({ id, color, onSelect, useDarkSwatch = false }: ColorPickerProps) {
  const selected = appearanceColors[color];

  return (
    <Dropdown
      aria-labelledby={id}
      className="settings-select"
      selectedOptions={[color]}
      value={selected.label}
      button={{
        children: <span className="settings-color-value">
          <span className="settings-swatch" aria-hidden="true" style={{ backgroundColor: useDarkSwatch ? selected.dark : selected.fill }} />
          {selected.label}
        </span>,
      }}
      listbox={{ className: "settings-color-list" }}
      positioning={{ strategy: "fixed", autoSize: false, overflowBoundaryPadding: 8 }}
      onOptionSelect={(_, { optionValue }) => {
        const option = colorOptions.find(([key]) => key === optionValue);
        if (option) onSelect(option[0]);
      }}
    >
      {colorOptions.map(([value, colors]) => (
        <Option key={value} value={value} text={colors.label}>
          <span className="settings-color-value">
            <span className="settings-swatch" aria-hidden="true" style={{ backgroundColor: useDarkSwatch ? colors.dark : colors.fill }} />
            {colors.label}
          </span>
        </Option>
      ))}
    </Dropdown>
  );
}

export default function AppearanceSettings({ appearance, onAppearanceChange }: AppearanceProps) {
  const customized = appearance.mode !== defaultAppearance.mode ||
    appearance.iconColor !== defaultAppearance.iconColor || appearance.accentColor !== defaultAppearance.accentColor;

  return (
    <section className="settings-card settings-appearance" aria-labelledby="appearance-heading">
      <header><h2 id="appearance-heading">Appearance</h2></header>
      <div className="settings-appearance-row">
        <WeatherSunnyRegular className="settings-row-icon" aria-hidden="true" />
        <div className="settings-row-label">
          <span id="settings-background-label">Background</span>
          <p>Choose light or dark surfaces for RollCall.</p>
        </div>
        <Dropdown
          aria-labelledby="settings-background-label"
          className="settings-select"
          value={appearance.mode === "dark" ? "Dark" : "Light"}
          selectedOptions={[appearance.mode]}
          onOptionSelect={(_, { optionValue }) => {
            if (optionValue === "light" || optionValue === "dark") {
              onAppearanceChange({ ...appearance, mode: optionValue });
            }
          }}
        >
          <Option value="light">Light</Option>
          <Option value="dark">Dark</Option>
        </Dropdown>
      </div>
      <div className="settings-appearance-row">
        <ColorRegular className="settings-row-icon" aria-hidden="true" />
        <div className="settings-row-label">
          <span id="settings-icon-color-label">Icon color</span>
          <p>Color for navigation and workspace icons.</p>
        </div>
        <ColorPicker id="settings-icon-color-label" color={appearance.iconColor}
          useDarkSwatch={appearance.mode === "dark"}
          onSelect={(iconColor) => onAppearanceChange({ ...appearance, iconColor })} />
      </div>
      <div className="settings-appearance-row">
        <PaintBrushRegular className="settings-row-icon" aria-hidden="true" />
        <div className="settings-row-label">
          <span id="settings-highlight-color-label">Highlight color</span>
          <p>Color for primary buttons and selected items.</p>
        </div>
        <ColorPicker id="settings-highlight-color-label" color={appearance.accentColor}
          onSelect={(accentColor) => onAppearanceChange({ ...appearance, accentColor })} />
      </div>
      {customized && <div className="settings-appearance-footer">
        <Button appearance="subtle" size="small" onClick={() => onAppearanceChange(defaultAppearance)}>Restore defaults</Button>
      </div>}
    </section>
  );
}

