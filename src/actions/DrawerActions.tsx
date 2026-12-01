import { useState } from "react";
import { useQuickActions } from "./QuickActionsContext";
import { ChevronIcon } from "./icons";

interface DrawerActionsProps {
  projectId: string;
  defaultEditorId: string;
}

/** Drawer footer: default editor, "Open with" other editors, Explorer, terminal. */
export function DrawerActions({ projectId, defaultEditorId }: DrawerActionsProps) {
  const actions = useQuickActions();
  const [isMenuOpen, setIsMenuOpen] = useState(false);
  const others = actions.editors.filter((e) => e.id !== defaultEditorId);
  const editorLabel = actions.defaultEditorName ? `Open in ${actions.defaultEditorName}` : "Open in editor";

  return (
    <footer className="drawer__footer">
      <div
        className="split-btn"
        onKeyDown={(e) => {
          if (e.key === "Escape" && isMenuOpen) {
            e.stopPropagation();
            setIsMenuOpen(false);
          }
        }}
      >
        <button type="button" className="btn btn-primary split-btn__main" onClick={() => actions.openEditor(projectId)}>
          {editorLabel}
        </button>
        {others.length > 0 && (
          <button
            type="button"
            className="btn btn-primary split-btn__toggle"
            aria-label="Open with"
            aria-haspopup="menu"
            aria-expanded={isMenuOpen}
            onClick={() => setIsMenuOpen((open) => !open)}
          >
            <ChevronIcon />
          </button>
        )}
        {isMenuOpen && (
          <ul className="menu" role="menu" aria-label="Open with">
            {others.map((editor) => (
              <li key={editor.id} role="none">
                <button
                  type="button"
                  role="menuitem"
                  className="menu__item"
                  onClick={() => {
                    setIsMenuOpen(false);
                    actions.openEditor(projectId, editor.id);
                  }}
                >
                  {editor.name}
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
      <button type="button" className="btn" onClick={() => actions.openExplorer(projectId)}>
        Open in Explorer
      </button>
      <button type="button" className="btn" onClick={() => actions.openTerminal(projectId)}>
        Open terminal here
      </button>
    </footer>
  );
}
