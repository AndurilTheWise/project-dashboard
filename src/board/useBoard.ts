import { useCallback, useEffect, useRef, useState } from "react";
import { type Board, errorMessage, getBoard, rescan } from "../api/catalog";

export interface BoardState {
  board: Board | null;
  isScanning: boolean;
  error: string | null;
  refresh: () => void;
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

  return { board, isScanning, error, refresh };
}
