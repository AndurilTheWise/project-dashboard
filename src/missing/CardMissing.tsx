import { ConfirmRemove } from "./ConfirmRemove";

interface CardMissingProps {
  path: string;
  onLocate: () => void;
  onRemove: () => void;
}

/** A Missing card's old path and its Locate… / Remove buttons (in place of quick actions). */
export function CardMissing({ path, onLocate, onRemove }: CardMissingProps) {
  return (
    <>
      <p className="card__old-path mono" title={path}>
        {path}
      </p>
      <div className="card__missing-actions">
        <button type="button" className="btn btn-sm" onClick={onLocate}>
          Locate…
        </button>
        <ConfirmRemove onRemove={onRemove} />
      </div>
    </>
  );
}
