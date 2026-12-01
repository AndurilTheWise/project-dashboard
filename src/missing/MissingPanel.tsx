import "./missing.css";
import { useCallback, useEffect, useRef, useState } from "react";
import { errorMessage } from "../api/catalog";
import { type FolderCheck, checkFolder, pickFolder } from "../api/missing";
import { ConfirmRemove } from "./ConfirmRemove";

interface MissingPanelProps {
  path: string;
  /** Open the folder picker as soon as the panel appears (the card's Locate… button). */
  autoLocate: boolean;
  /** Saves the new location; resolves to an error message, or `null` on success. */
  onLocate: (path: string) => Promise<string | null>;
  onRemove: () => void;
}

interface Picked {
  path: string;
  check: FolderCheck;
}

function describe(check: FolderCheck): string {
  if (!check.isRepo) return "Folder found. It is not a git repo.";
  return check.branch
    ? `Folder found. It is a git repo on branch ${check.branch}.`
    : "Folder found. It is a git repo.";
}

/** The drawer's Missing panel: Locate… (pick, check, confirm) or Remove (docs/spec.md §6.2). */
export function MissingPanel({ path, autoLocate, onLocate, onRemove }: MissingPanelProps) {
  const [picked, setPicked] = useState<Picked | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);
  const autoStarted = useRef(false);

  const browse = useCallback(async () => {
    setError(null);
    setIsBusy(true);
    try {
      const chosen = await pickFolder();
      if (chosen === null) return;
      setPicked({ path: chosen, check: await checkFolder(chosen) });
    } catch (e: unknown) {
      setError(errorMessage(e));
    } finally {
      setIsBusy(false);
    }
  }, []);

  useEffect(() => {
    if (autoLocate && !autoStarted.current) {
      autoStarted.current = true;
      void browse();
    }
  }, [autoLocate, browse]);

  const confirm = async () => {
    if (!picked) return;
    setIsBusy(true);
    const failure = await onLocate(picked.path);
    setIsBusy(false);
    if (failure) setError(failure);
  };

  return (
    <section className="missing-panel" aria-label="Missing folder">
      <div className="missing-panel__title">
        <span className="badge badge--missing">Missing</span>
        <strong>This folder is no longer where it used to be</strong>
      </div>
      <p className="missing-panel__path mono">{path}</p>

      {picked ? (
        <div className="locate-box">
          <span className="drawer__section-title">New location</span>
          <p className="locate-box__path mono">{picked.path}</p>
          <p className="locate-box__found">{describe(picked.check)}</p>
          <p className="drawer__hint">Status, Tags and description stay with the Project.</p>
          <div className="missing-panel__actions">
            <button type="button" className="btn btn-primary" disabled={isBusy} onClick={() => void confirm()}>
              Use this folder
            </button>
            <button type="button" className="btn" disabled={isBusy} onClick={() => void browse()}>
              Browse…
            </button>
            <button
              type="button"
              className="btn"
              onClick={() => {
                setPicked(null);
                setError(null);
              }}
            >
              Cancel
            </button>
          </div>
        </div>
      ) : (
        <div className="missing-panel__actions">
          <button type="button" className="btn btn-primary" disabled={isBusy} onClick={() => void browse()}>
            Locate…
          </button>
          <ConfirmRemove onRemove={onRemove} size="md" />
        </div>
      )}

      {error && (
        <p className="missing-panel__error" role="alert">
          {error}
        </p>
      )}
      <p className="missing-panel__note">Remove only takes it off the dashboard. Nothing on disk is changed.</p>
    </section>
  );
}
