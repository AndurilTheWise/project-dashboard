import { type ReactNode, createContext, useCallback, useContext, useEffect, useMemo, useState } from "react";
import { errorMessage } from "../api/catalog";
import { type Editor, listEditors, openInEditor, openInExplorer, openTerminal } from "../api/launch";

export interface QuickActions {
  /** Editors found on this PC, in menu order. */
  editors: readonly Editor[];
  /** Name of the default editor, if it was found. */
  defaultEditorName: string | null;
  openEditor: (projectId: string, editorId?: string) => void;
  openExplorer: (projectId: string) => void;
  openTerminal: (projectId: string) => void;
  /** Last launch failure, shown as a toast; `null` when there is none. */
  failure: string | null;
  dismissFailure: () => void;
}

const QuickActionsContext = createContext<QuickActions | null>(null);

const EDITOR_HINT = 'Try "Open with" in the Project\'s details.';

interface ProviderProps {
  defaultEditorId: string;
  children: ReactNode;
}

/** Launches are silent on success; a failure becomes a short toast (docs/spec.md §7). */
export function QuickActionsProvider({ defaultEditorId, children }: ProviderProps) {
  const [editors, setEditors] = useState<readonly Editor[]>([]);
  const [failure, setFailure] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    listEditors()
      .then((found) => {
        if (!cancelled) setEditors(found);
      })
      .catch((e: unknown) => {
        if (!cancelled) setFailure(errorMessage(e));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  const run = useCallback((launch: Promise<void>, hint?: string) => {
    launch.then(
      () => setFailure(null),
      (e: unknown) => setFailure(hint ? `${errorMessage(e)}. ${hint}` : errorMessage(e)),
    );
  }, []);

  const dismissFailure = useCallback(() => setFailure(null), []);

  const value = useMemo<QuickActions>(
    () => ({
      editors,
      defaultEditorName: editors.find((e) => e.id === defaultEditorId)?.name ?? null,
      openEditor: (id, editorId) => run(openInEditor(id, editorId), EDITOR_HINT),
      openExplorer: (id) => run(openInExplorer(id)),
      openTerminal: (id) => run(openTerminal(id)),
      failure,
      dismissFailure,
    }),
    [editors, defaultEditorId, failure, run, dismissFailure],
  );

  return <QuickActionsContext.Provider value={value}>{children}</QuickActionsContext.Provider>;
}

export function useQuickActions(): QuickActions {
  const actions = useContext(QuickActionsContext);
  if (!actions) throw new Error("useQuickActions must be used inside QuickActionsProvider");
  return actions;
}
