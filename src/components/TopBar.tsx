import "./top-bar.css";
import "../search/search.css";
import { SearchBox } from "../search/SearchBox";

interface TopBarProps {
  projectCount: number;
  isScanning: boolean;
  onRefresh: () => void;
  query: string;
  onQueryChange: (query: string) => void;
  onAddFolder: () => void;
  onOpenSettings: () => void;
}

export function TopBar({
  projectCount,
  isScanning,
  onRefresh,
  query,
  onQueryChange,
  onAddFolder,
  onOpenSettings,
}: TopBarProps) {
  const countLabel = `${projectCount} ${projectCount === 1 ? "Project" : "Projects"}`;

  return (
    <header className="top-bar">
      <div className="top-bar__brand">
        <svg width="26" height="26" viewBox="0 0 26 26" aria-hidden="true">
          <rect x="1" y="1" width="24" height="24" rx="7" fill="#1A2C57" stroke="#43619A" />
          <rect x="6" y="7" width="3" height="12" rx="1.5" fill="var(--status-active)" />
          <rect x="11.5" y="7" width="3" height="8" rx="1.5" fill="var(--status-paused)" />
          <rect x="17" y="7" width="3" height="5" rx="1.5" fill="var(--status-done)" />
        </svg>
        <h1 className="top-bar__title">Project Dashboard</h1>
        <span className="top-bar__count">{countLabel}</span>
      </div>
      <div className="top-bar__search">
        <SearchBox value={query} onChange={onQueryChange} />
      </div>
      <button
        className="btn"
        type="button"
        onClick={onRefresh}
        disabled={isScanning}
        title="Rescan folders"
      >
        <svg
          className={isScanning ? "btn__icon btn__icon--spin" : "btn__icon"}
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <path d="M20 11a8 8 0 1 0-2.3 6.3" />
          <path d="M20 4v7h-7" />
        </svg>
        {isScanning ? "Scanning…" : "Refresh"}
      </button>
      <button className="btn btn-primary" type="button" onClick={onAddFolder} title="Add a folder to the dashboard">
        + Add folder
      </button>
      <button
        className="btn top-bar__settings"
        type="button"
        onClick={onOpenSettings}
        aria-label="Settings"
        title="Settings"
        data-settings-button
      >
        <svg
          width="16"
          height="16"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.8"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <path d="M4 7h10M18 7h2M4 17h4M12 17h8" />
          <circle cx="16" cy="7" r="2" />
          <circle cx="10" cy="17" r="2" />
        </svg>
      </button>
    </header>
  );
}
