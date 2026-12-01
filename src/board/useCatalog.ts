import { useCallback, useEffect, useRef, useState } from "react";
import { type Catalog, errorMessage, getCatalog, rescan } from "../api/catalog";

export interface CatalogState {
  catalog: Catalog | null;
  isScanning: boolean;
  error: string | null;
  refresh: () => void;
}

/**
 * Loads the Catalog for an instant first render, then scans in the background
 * (docs/spec.md §4.1). `refresh` runs another scan; overlapping scans are ignored.
 */
export function useCatalog(): CatalogState {
  const [catalog, setCatalog] = useState<Catalog | null>(null);
  const [isScanning, setIsScanning] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const scanning = useRef(false);

  const runScan = useCallback(async () => {
    if (scanning.current) return;
    scanning.current = true;
    setIsScanning(true);
    try {
      setCatalog(await rescan());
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
        const loaded = await getCatalog();
        if (cancelled) return;
        setCatalog(loaded);
        if (loaded.settings.rescanOnStartup) await runScan();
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

  return { catalog, isScanning, error, refresh };
}
