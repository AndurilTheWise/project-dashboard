import { useState } from "react";

interface TrustFolderProps {
  /** Resolves to an error message, or `null` on success. */
  onTrust: () => Promise<string | null>;
}

/** Explains an owner-mismatch refusal and offers "Trust this folder", confirmed first. */
export function TrustFolder({ onTrust }: TrustFolderProps) {
  const [isConfirming, setIsConfirming] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [isBusy, setIsBusy] = useState(false);

  const trust = async () => {
    setIsBusy(true);
    const failure = await onTrust();
    setIsBusy(false);
    setError(failure);
    if (!failure) setIsConfirming(false);
  };

  return (
    <div className="git-problem">
      <p className="git-problem__title">Git refused to read this folder (owner mismatch)</p>
      <p className="drawer__hint">
        The folder belongs to another Windows user, for example because it was copied from another PC or drive.
      </p>
      {isConfirming ? (
        <div className="git-problem__confirm">
          <p className="drawer__hint">
            This adds the folder to git's global <code className="mono">safe.directory</code> list. Only do this
            for folders you own.
          </p>
          <div className="git-problem__actions">
            <button type="button" className="btn btn-primary btn-sm" disabled={isBusy} onClick={() => void trust()}>
              Yes, trust it
            </button>
            <button type="button" className="btn btn-sm" onClick={() => setIsConfirming(false)}>
              Cancel
            </button>
          </div>
        </div>
      ) : (
        <div className="git-problem__actions">
          <button type="button" className="btn btn-sm" onClick={() => setIsConfirming(true)}>
            Trust this folder
          </button>
        </div>
      )}
      {error && (
        <p className="missing-panel__error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}
