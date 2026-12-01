import { useState } from "react";

interface ConfirmRemoveProps {
  onRemove: () => void;
  size?: "sm" | "md";
}

/** Remove, asked twice: the Catalog loses the Project's Status, Tags and description. */
export function ConfirmRemove({ onRemove, size = "sm" }: ConfirmRemoveProps) {
  const [isConfirming, setIsConfirming] = useState(false);
  const sizeClass = size === "sm" ? " btn-sm" : "";

  if (!isConfirming) {
    return (
      <button type="button" className={`btn btn-danger${sizeClass}`} onClick={() => setIsConfirming(true)}>
        Remove
      </button>
    );
  }
  return (
    <span className="confirm-remove">
      <span className="confirm-remove__question">Remove from dashboard?</span>
      <button type="button" className={`btn btn-danger${sizeClass}`} onClick={onRemove}>
        Yes, remove
      </button>
      <button type="button" className={`btn${sizeClass}`} onClick={() => setIsConfirming(false)}>
        Keep
      </button>
    </span>
  );
}
