import { useQuickActions } from "./QuickActionsContext";
import { EditorIcon, FolderIcon, TerminalIcon } from "./icons";

interface CardActionsProps {
  projectId: string;
}

/** The small toolbar that appears on a card on hover or focus. */
export function CardActions({ projectId }: CardActionsProps) {
  const actions = useQuickActions();
  const editorLabel = actions.defaultEditorName ? `Open in ${actions.defaultEditorName}` : "Open in editor";

  return (
    <div className="card-actions">
      <button type="button" className="icon-btn" aria-label={editorLabel} title={editorLabel} onClick={() => actions.openEditor(projectId)}>
        <EditorIcon />
      </button>
      <button type="button" className="icon-btn" aria-label="Open in Explorer" title="Open in Explorer" onClick={() => actions.openExplorer(projectId)}>
        <FolderIcon />
      </button>
      <button type="button" className="icon-btn" aria-label="Open terminal here" title="Open terminal here" onClick={() => actions.openTerminal(projectId)}>
        <TerminalIcon />
      </button>
    </div>
  );
}
