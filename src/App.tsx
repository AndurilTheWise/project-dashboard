import { Board } from "./board/Board";
import { useCatalog } from "./board/useCatalog";
import { ErrorBanner } from "./components/ErrorBanner";
import { TopBar } from "./components/TopBar";

export default function App() {
  const { catalog, isScanning, error, refresh } = useCatalog();
  const projects = catalog?.projects ?? [];

  return (
    <div className="app">
      <TopBar projectCount={projects.length} isScanning={isScanning} onRefresh={refresh} />
      {error && <ErrorBanner message={error} />}
      <Board projects={projects} />
    </div>
  );
}
