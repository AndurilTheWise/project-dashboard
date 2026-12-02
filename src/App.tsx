import "./git/git.css";
import "./addFolder/add-folder.css";
import { useCallback, useEffect, useMemo, useState } from "react";
import { focusAddedCard } from "./addFolder/focusAddedCard";
import { QuickActionsProvider, useQuickActions } from "./actions/QuickActionsContext";
import type { ProjectHealth } from "./api/catalog";
import { Board } from "./board/Board";
import type { CardHandlers } from "./board/cardHandlers";
import { useBoard } from "./board/useBoard";
import { ErrorBanner } from "./components/ErrorBanner";
import { Toast } from "./components/Toast";
import { TopBar } from "./components/TopBar";
import { ProjectDrawer } from "./drawer/ProjectDrawer";
import { GitMissingBanner } from "./git/GitMissingBanner";
import { NoResults } from "./search/NoResults";
import { SettingsDrawer } from "./settings/SettingsDrawer";
import { matchesQuery } from "./search/matches";

const NO_HEALTH: Readonly<Record<string, ProjectHealth>> = {};

/** Puts keyboard focus back on a Project's card (it may have moved column meanwhile). */
function focusCard(id: string): void {
  const button = document.querySelector<HTMLButtonElement>(`[data-project-id="${CSS.escape(id)}"] .card__open`);
  button?.focus();
}

export default function App() {
  const {
    board,
    isScanning,
    error,
    refresh,
    updateProject,
    locateProject,
    removeProject,
    trustFolder,
    addFolder,
    addScanRoot,
    removeScanRoot,
    updateSettings,
  } = useBoard();
  const [isSettingsOpen, setIsSettingsOpen] = useState(false);
  const [focusId, setFocusId] = useState<string | null>(null);
  const [openId, setOpenId] = useState<string | null>(null);
  const [autoLocate, setAutoLocate] = useState(false);
  const [query, setQuery] = useState("");
  const projects = board?.catalog.projects ?? [];
  const visible = useMemo(() => projects.filter((p) => matchesQuery(p, query)), [projects, query]);
  const hasNoMatches = query.trim() !== "" && visible.length === 0;
  const health = board?.health ?? NO_HEALTH;
  const isGitMissing = Object.values(health).some((h) => h.kind === "unavailable");
  const openProject = projects.find((p) => p.id === openId);
  const now = new Date();
  const defaultEditorId = board?.catalog.settings.defaultEditor ?? "vscode";

  const handlers = useMemo<CardHandlers>(
    () => ({
      onOpen: (id) => {
        setAutoLocate(false);
        setOpenId(id);
      },
      onLocate: (id) => {
        setAutoLocate(true);
        setOpenId(id);
      },
      onRemove: (id) => void removeProject(id),
      onPatch: (id, patch) => void updateProject(id, patch),
    }),
    [removeProject, updateProject],
  );

  const onAddFolder = useCallback(async () => {
    const id = await addFolder();
    if (id === null) return;
    setQuery("");
    setFocusId(id);
  }, [addFolder]);

  // Runs after the board re-renders with the added card (and without a hiding search).
  useEffect(() => {
    if (focusId && focusAddedCard(focusId)) setFocusId(null);
  }, [focusId, board, query]);

  const close = useCallback(() => {
    if (openId) focusCard(openId);
    setOpenId(null);
  }, [openId]);

  return (
    <QuickActionsProvider defaultEditorId={defaultEditorId}>
      <div className="app">
        <TopBar
          projectCount={projects.length}
          isScanning={isScanning}
          onRefresh={refresh}
          query={query}
          onQueryChange={setQuery}
          onAddFolder={() => void onAddFolder()}
          onOpenSettings={() => setIsSettingsOpen(true)}
        />
        {error && <ErrorBanner message={error} />}
        {isGitMissing && <GitMissingBanner />}
        {hasNoMatches ? (
          <NoResults query={query} onClear={() => setQuery("")} />
        ) : (
          <Board projects={visible} health={health} now={now} handlers={handlers} />
        )}
        {openProject && (
          <ProjectDrawer
            project={openProject}
            health={health[openProject.id]}
            now={now}
            defaultEditorId={defaultEditorId}
            onUpdate={(patch) => void updateProject(openProject.id, patch)}
            autoLocate={autoLocate}
            onLocate={(path) => locateProject(openProject.id, path)}
            onRemove={() => void removeProject(openProject.id)}
            onTrust={() => trustFolder(openProject.id)}
            onClose={close}
          />
        )}
        {isSettingsOpen && board && (
          <SettingsDrawer
            catalog={board.catalog}
            onAddScanRoot={addScanRoot}
            onRemoveScanRoot={removeScanRoot}
            onUpdateSettings={updateSettings}
            onClose={() => {
              setIsSettingsOpen(false);
              document.querySelector<HTMLButtonElement>("[data-settings-button]")?.focus();
            }}
          />
        )}
        <LaunchFailureToast />
      </div>
    </QuickActionsProvider>
  );
}

function LaunchFailureToast() {
  const { failure, dismissFailure } = useQuickActions();
  return failure ? <Toast message={failure} onDismiss={dismissFailure} /> : null;
}
