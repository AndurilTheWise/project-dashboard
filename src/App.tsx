import { Board } from "./board/Board";
import { useBoard } from "./board/useBoard";
import { ErrorBanner } from "./components/ErrorBanner";
import { TopBar } from "./components/TopBar";

const NO_HEALTH = {};

export default function App() {
  const { board, isScanning, error, refresh } = useBoard();
  const projects = board?.catalog.projects ?? [];

  return (
    <div className="app">
      <TopBar projectCount={projects.length} isScanning={isScanning} onRefresh={refresh} />
      {error && <ErrorBanner message={error} />}
      <Board projects={projects} health={board?.health ?? NO_HEALTH} now={new Date()} />
    </div>
  );
}
