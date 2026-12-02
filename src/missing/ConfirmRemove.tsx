import { useState } from "react";

interface ConfirmRemoveProps {
  onRemove: () => void;
  size?: "sm" | "md";
  /** Shown before "Yes, remove". */
  question?: string;
  /** Accessible name of the first Remove button, when "Remove" alone is ambiguous. */
  label?: string;
}

/** Remove, asked twice: the Catalog loses the Project's Status, Tags and description. */
export function ConfirmRemove({ onRemove, size = "sm", question = "Remove from dashboard?", label }: ConfirmRemoveProps) {
  const [isConfirming, setIsConfirming] = useState(false);
  const sizeClass = size === "sm" ? " btn-sm" : "";

  if (!isConfirming) {
    return (
      <button
        type="button"
        className={`btn btn-danger${sizeClass}`}
        aria-label={label}
        onClick={() => setIsConfirming(true)}
      >
        Remove
      </button>
    );
  }
  return (
    <span className="confirm-remove">
      <span className="confirm-remove__question">{question}</span>
      <button type="button" className={`btn btn-danger${sizeClass}`} onClick={onRemove}>
        Yes, remove
      </button>
      <button type="button" className={`btn${sizeClass}`} onClick={() => setIsConfirming(false)}>
        Keep
      </button>
    </span>
  );
}
