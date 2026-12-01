import { useId, useState } from "react";

interface DescriptionFieldProps {
  value: string;
  onSave: (description: string) => void;
}

/** Editable description; saves when the field loses focus, only if it changed. */
export function DescriptionField({ value, onSave }: DescriptionFieldProps) {
  const [draft, setDraft] = useState(value);
  const fieldId = useId();
  const hintId = useId();

  return (
    <div className="drawer__field">
      <label className="drawer__section-title" htmlFor={fieldId}>
        Description
      </label>
      <textarea
        id={fieldId}
        className="field"
        rows={2}
        placeholder="No description"
        aria-describedby={hintId}
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        onBlur={() => {
          if (draft.trim() !== value) onSave(draft.trim());
        }}
      />
      <span id={hintId} className="drawer__hint">
        Starts from the README. Edits are saved in the dashboard only.
      </span>
    </div>
  );
}
