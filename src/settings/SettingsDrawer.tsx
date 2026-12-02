import "./settings.css";
import { useEffect, useId, useRef, useState } from "react";
import { type Catalog, errorMessage } from "../api/catalog";
import { type SettingsPatch, openCatalogFolder } from "../api/settings";
import { DrawerCloseButton, DrawerShell } from "../drawer/DrawerShell";
import { EditorPicker } from "./EditorPicker";
import { ScanRootList } from "./ScanRootList";
import { TerminalPicker } from "./TerminalPicker";

interface SettingsDrawerProps {
  catalog: Catalog;
  /** Each resolves to an error message, or `null` on success. */
  onAddScanRoot: (path: string) => Promise<string | null>;
  onRemoveScanRoot: (id: string) => Promise<string | null>;
  onUpdateSettings: (patch: SettingsPatch) => Promise<string | null>;
  onClose: () => void;
}

/** Settings (docs/spec.md §6.4): Scan Roots, default editor, Terminal profile, Catalog folder. */
export function SettingsDrawer({
  catalog,
  onAddScanRoot,
  onRemoveScanRoot,
  onUpdateSettings,
  onClose,
}: SettingsDrawerProps) {
  const titleId = useId();
  const closeButton = useRef<HTMLButtonElement>(null);
  const [problem, setProblem] = useState<string | null>(null);

  useEffect(() => {
    closeButton.current?.focus();
  }, []);

  /** Runs a settings action and shows its error, if any, at the top of the drawer. */
  const report = async (action: Promise<string | null>): Promise<void> => {
    setProblem(await action);
  };

  return (
    <DrawerShell labelledBy={titleId} backdropLabel="Close settings" className="settings" onClose={onClose}>
      <header className="drawer__head">
        <div className="drawer__heading">
          <h2 id={titleId} className="drawer__title">
            Settings
          </h2>
          <p className="drawer__meta">Saved in the Catalog on this PC. Changes apply right away.</p>
        </div>
        <DrawerCloseButton buttonRef={closeButton} onClose={onClose} />
      </header>

      <div className="drawer__body">
        {problem && (
          <p className="settings__problem" role="alert">
            {problem}
          </p>
        )}
        <ScanRootList
          roots={catalog.scanRoots}
          onAdd={(path) => report(onAddScanRoot(path))}
          onRemove={(id) => report(onRemoveScanRoot(id))}
          onError={setProblem}
        />
        <EditorPicker
          value={catalog.settings.defaultEditor}
          onChange={(defaultEditor) => void report(onUpdateSettings({ defaultEditor }))}
        />
        <TerminalPicker
          value={catalog.settings.terminalProfile}
          onChange={(terminalProfile) => void report(onUpdateSettings({ terminalProfile }))}
          onError={setProblem}
        />
        <section className="settings__section" aria-labelledby={`${titleId}-catalog`}>
          <h3 id={`${titleId}-catalog`} className="drawer__section-title">
            Catalog
          </h3>
          <p className="drawer__hint">
            The dashboard's own record of your Projects, with a daily backup. Your folders are never changed.
          </p>
          <div>
            <button
              type="button"
              className="btn"
              onClick={() => openCatalogFolder().catch((e: unknown) => setProblem(errorMessage(e)))}
            >
              Open Catalog folder
            </button>
          </div>
        </section>
      </div>
    </DrawerShell>
  );
}
