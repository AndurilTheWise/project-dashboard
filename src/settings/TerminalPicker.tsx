import { useEffect, useId, useState } from "react";
import { errorMessage } from "../api/catalog";
import { type TerminalOptions, terminalOptions } from "../api/settings";

interface TerminalPickerProps {
  /** The saved profile name; `null` means Windows Terminal's default. */
  value: string | null;
  /** "" means Windows Terminal's default. */
  onChange: (profile: string) => void;
  onError: (message: string) => void;
}

/** The shell "Open terminal here" opens: a Windows Terminal profile, or Git Bash. */
export function TerminalPicker({ value, onChange, onError }: TerminalPickerProps) {
  const selectId = useId();
  const [options, setOptions] = useState<TerminalOptions | null>(null);

  useEffect(() => {
    let cancelled = false;
    terminalOptions()
      .then((found) => {
        if (!cancelled) setOptions(found);
      })
      .catch((e: unknown) => {
        if (!cancelled) onError(errorMessage(e));
      });
    return () => {
      cancelled = true;
    };
  }, [onError]);

  const profiles = options?.profiles ?? [];
  const isSavedMissing = options !== null && value !== null && !profiles.includes(value);

  return (
    <section className="settings__section">
      <label htmlFor={selectId} className="drawer__section-title">
        Terminal profile
      </label>
      <select
        id={selectId}
        className="field settings__select"
        value={value ?? ""}
        onChange={(e) => onChange(e.target.value)}
        disabled={options === null}
      >
        <option value="">Windows Terminal default</option>
        {profiles.map((name) => (
          <option key={name} value={name}>
            {name}
          </option>
        ))}
        {isSavedMissing && <option value={value}>{`${value} (not found)`}</option>}
      </select>
      <p className="drawer__hint">
        {options !== null && !options.hasWindowsTerminal
          ? "Windows Terminal isn't installed, so a PowerShell window opens instead (Git Bash still opens Git Bash)."
          : 'Used by "Open terminal here".'}
      </p>
    </section>
  );
}
