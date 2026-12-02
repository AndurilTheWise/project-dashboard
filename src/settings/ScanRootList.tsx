import { useId, useState } from "react";
import { type ScanRoot, errorMessage } from "../api/catalog";
import { pickFolder } from "../api/missing";
import { ConfirmRemove } from "../missing/ConfirmRemove";

interface ScanRootListProps {
  roots: readonly ScanRoot[];
  onAdd: (path: string) => Promise<void>;
  onRemove: (id: string) => Promise<void>;
  onError: (message: string) => void;
}

/** The folders searched for repos, with Add (folder picker) and Remove (asked twice). */
export function ScanRootList({ roots, onAdd, onRemove, onError }: ScanRootListProps) {
  const headingId = useId();
  const [isBusy, setIsBusy] = useState(false);

  const run = async (work: () => Promise<void>): Promise<void> => {
    setIsBusy(true);
    try {
      await work();
    } catch (e: unknown) {
      onError(errorMessage(e));
    } finally {
      setIsBusy(false);
    }
  };

  const add = () =>
    run(async () => {
      const path = await pickFolder();
      if (path !== null) await onAdd(path);
    });

  return (
    <section className="settings__section" aria-labelledby={headingId}>
      <h3 id={headingId} className="drawer__section-title">
        Scan Roots
      </h3>
      <p className="drawer__hint">Folders searched up to 3 levels deep for git repos.</p>
      <ul className="scan-roots" aria-labelledby={headingId} aria-busy={isBusy}>
        {roots.map((root) => (
          <li key={root.id} className="scan-root">
            <svg className="scan-root__icon" width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinejoin="round" aria-hidden="true">
              <path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" />
            </svg>
            <span className="scan-root__path mono" title={root.path}>
              {root.path}
            </span>
            {root.builtIn && <span className="scan-root__chip">Built-in</span>}
            <span className="scan-root__remove">
              <ConfirmRemove
                label={`Remove ${root.path}`}
                question="Projects you edited stay. Remove?"
                onRemove={() => void run(() => onRemove(root.id))}
              />
            </span>
          </li>
        ))}
        {roots.length === 0 && <li className="scan-roots__empty">No Scan Roots. Only folders you add by hand appear.</li>}
      </ul>
      <div>
        <button type="button" className="btn" onClick={() => void add()} disabled={isBusy}>
          {isBusy ? "Scanning…" : "+ Add Scan Root"}
        </button>
      </div>
    </section>
  );
}
