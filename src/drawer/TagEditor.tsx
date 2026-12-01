import { useState } from "react";

interface TagEditorProps {
  tags: readonly string[];
  onChange: (tags: string[]) => void;
}

/** Removable Tag chips plus an "Add tag, press Enter" input. Duplicates are ignored, case is kept. */
export function TagEditor({ tags, onChange }: TagEditorProps) {
  const [draft, setDraft] = useState("");

  const add = () => {
    const tag = draft.trim();
    setDraft("");
    const exists = tags.some((t) => t.toLowerCase() === tag.toLowerCase());
    if (tag && !exists) onChange([...tags, tag]);
  };

  return (
    <div className="drawer__field">
      <h3 className="drawer__section-title">Tags</h3>
      <div className="tag-editor">
        {tags.map((tag) => (
          <span key={tag} className="chip chip--removable">
            {tag}
            <button
              type="button"
              className="chip__remove"
              aria-label={`Remove tag ${tag}`}
              onClick={() => onChange(tags.filter((t) => t !== tag))}
            >
              <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.6" strokeLinecap="round" aria-hidden="true">
                <path d="M6 6l12 12M18 6 6 18" />
              </svg>
            </button>
          </span>
        ))}
        <input
          className="field tag-editor__input"
          type="text"
          aria-label="Add tag"
          placeholder="Add tag, press Enter"
          maxLength={50}
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              add();
            }
          }}
        />
      </div>
    </div>
  );
}
