import "./top-bar.css";

interface TopBarProps {
  projectCount: number;
}

export function TopBar({ projectCount }: TopBarProps) {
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
    </header>
  );
}
