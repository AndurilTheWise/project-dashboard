import { useId } from "react";
import { useQuickActions } from "../actions/QuickActionsContext";

interface EditorPickerProps {
  /** Id of the current default editor. */
  value: string;
  onChange: (editorId: string) => void;
}

/** The default editor for "Open in editor", chosen from the editors found on this PC. */
export function EditorPicker({ value, onChange }: EditorPickerProps) {
  const headingId = useId();
  const { editors } = useQuickActions();
  const isMissing = editors.length > 0 && !editors.some((e) => e.id === value);

  return (
    <section className="settings__section">
      <h3 id={headingId} className="drawer__section-title">
        Default editor
      </h3>
      {editors.length === 0 ? (
        <p className="drawer__hint">No editors were found on this PC.</p>
      ) : (
        <div className="choice-group" role="radiogroup" aria-labelledby={headingId}>
          {editors.map((editor) => (
            <label key={editor.id} className="choice">
              <input
                type="radio"
                name={headingId}
                value={editor.id}
                checked={editor.id === value}
                onChange={() => onChange(editor.id)}
              />
              <span className="choice__label">{editor.name}</span>
            </label>
          ))}
        </div>
      )}
      {isMissing && <p className="drawer__hint">The saved default editor isn't installed any more. Pick another.</p>}
    </section>
  );
}
