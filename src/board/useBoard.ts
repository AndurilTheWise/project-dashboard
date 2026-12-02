import { useCallback, useEffect, useRef, useState } from "react";
import {
  type Board,
  type ProjectPatch,
  errorMessage,
  getBoard,
  rescan,
  updateProject as saveProject,
} from "../api/catalog";
import { addFolder as saveFolder } from "../api/folders";
import { trustFolder as trustGitFolder } from "../api/git";
import { type SettingsPatch, addScanRoot as saveRoot, removeScanRoot as dropRoot, updateSettings as saveSettings } from "../api/settings";
import { locateProject as saveLocation, pickFolder, removeProject as dropProject } from "../api/missing";

export interface BoardState {
  board: Board | null;
  isScanning: boolean;
  error: string | null;
  refresh: () => void;
  updateProject: (id: string, patch: ProjectPatch) => Promise<void>;
  /** Resolves to an error message, or `null` on success. */
  locateProject: (id: string, path: string) => Promise<string | null>;
  removeProject: (id: string) => Promise<void>;
  /** Resolves to an error message, or `null` on success. */
  trustFolder: (id: string) => Promise<string | null>;
  /** "+ Add folder": opens the folder picker and adds the choice. Resolves to the Project id to focus, or `null`. */
  addFolder: () => Promise<string | null>;
  /** Settings actions; each resolves to an error message, or `null` on success. */
  addScanRoot: (path: string) => Promise<string | null>;
  removeScanRoot: (id: string) => Promise<string | null>;
  updateSettings: (patch: SettingsPatch) => Promise<string | null>;
}

/** Runs a command that returns the board; resolves to its error message, or `null`. */
async function applyBoard(command: Promise<Board>, setBoard: (b: Board) => void): Promise<string | null> {
  try {
    setBoard(await command);
    return null;
  } catch (e: unknown) {
    return errorMessage(e);
  }
}

/**
 * Loads the saved board for an instant first render, then scans in the background
 * (docs/spec.md §4.1). `refresh` runs another scan; overlapping scans are ignored.
 */
export function useBoard(): BoardState {
  const [board, setBoard] = useState<Board | null>(null);
  const [isScanning, setIsScanning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const scanning = useRef(false);

  const runScan = useCallback(async () => {
    if (scanning.current) return;
    scanning.current = true;
    setIsScanning(true);
    try {
      setBoard(await rescan());
      setError(null);
    } catch (e: unknown) {
      setError(errorMessage(e));
    } finally {
      scanning.current = false;
      setIsScanning(false);
    }
  }, []);

  useEffect(() => {
    let cancelled = false;
    (async () => {
      try {
        const loaded = await getBoard();
        if (cancelled) return;
        setBoard(loaded);
        if (loaded.catalog.settings.rescanOnStartup) await runScan();
      } catch (e: unknown) {
        if (!cancelled) setError(errorMessage(e));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [runScan]);

  const refresh = useCallback(() => {
    void runScan();
  }, [runScan]);

  const updateProject = useCallback(async (id: string, patch: ProjectPatch) => {
    try {
      setBoard(await saveProject(id, patch));
      setError(null);
    } catch (e: unknown) {
      setError(errorMessage(e));
    }
  }, []);

  const locateProject = useCallback(async (id: string, path: string) => {
    try {
      setBoard(await saveLocation(id, path));
      return null;
    } catch (e: unknown) {
      return errorMessage(e);
    }
  }, []);

  const removeProject = useCallback(async (id: string) => {
    try {
      setBoard(await dropProject(id));
      setError(null);
    } catch (e: unknown) {
      setError(errorMessage(e));
    }
  }, []);

  const trustFolder = useCallback(async (id: string) => {
    try {
      setBoard(await trustGitFolder(id));
      return null;
    } catch (e: unknown) {
      return errorMessage(e);
    }
  }, []);

  const addFolder = useCallback(async () => {
    try {
      const path = await pickFolder();
      if (path === null) return null;
      const added = await saveFolder(path);
      setBoard(added.board);
      setError(null);
      return added.projectId;
    } catch (e: unknown) {
      setError(errorMessage(e));
      return null;
    }
  }, []);

  const addScanRoot = useCallback((path: string) => applyBoard(saveRoot(path), setBoard), []);
  const removeScanRoot = useCallback((id: string) => applyBoard(dropRoot(id), setBoard), []);
  const updateSettings = useCallback((patch: SettingsPatch) => applyBoard(saveSettings(patch), setBoard), []);

  return {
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
  };
}
