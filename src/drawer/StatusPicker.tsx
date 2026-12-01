import { type ProjectStatus, STATUS_COLUMNS } from "../board/statuses";

interface StatusPickerProps {
  value: ProjectStatus;
  onChange: (status: ProjectStatus) => void;
}

/** Four-way segmented Project Status picker in the Status colours. */
export function StatusPicker({ value, onChange }: StatusPickerProps) {
  return (
    <div className="status-picker" role="radiogroup" aria-label="Project Status">
      {STATUS_COLUMNS.map(({ status, label }) => (
        <button
          key={status}
          type="button"
          role="radio"
          aria-checked={status === value}
          className={`status-picker__option status-${status}`}
          onClick={() => {
            if (status !== value) onChange(status);
          }}
        >
          <span className="status-mark" aria-hidden="true" />
          {label}
        </button>
      ))}
    </div>
  );
}
