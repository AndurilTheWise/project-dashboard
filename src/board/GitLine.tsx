import type { ProjectHealth, RepoHealth } from "../api/catalog";

interface GitLineProps {
  health: ProjectHealth | undefined;
}

/** The compact git summary on a card (docs/spec.md §5.2). Nothing before the first scan. */
export function GitLine({ health }: GitLineProps) {
  switch (health?.kind) {
    case "repo":
      return <RepoLine health={health} />;
    case "notRepo":
      return <div className="git mono">not a git repo</div>;
    case "error":
      return (
        <div className="git mono">
          <span className="git__warn" title={health.message}>
            git error
          </span>
        </div>
      );
    case "untrusted":
      return (
        <div className="git mono">
          <span className="git__warn">Git refused to read this folder (owner mismatch)</span>
        </div>
      );
    case "pathTooLong":
      return (
        <div className="git mono">
          <span className="git__warn" title={health.message}>
            git error: path too long
          </span>
        </div>
      );
    case "unavailable":
      return <div className="git mono">git unavailable</div>;
    default:
      return null;
  }
}

function RepoLine({ health }: { health: RepoHealth }) {
  const uncommitted = health.changed + health.untracked;
  const isClean = uncommitted === 0 && health.ahead === 0 && health.upstream !== null && !health.operation;

  return (
    <div className="git mono">
      {health.branch !== null ? (
        <span className="git__branch">
          <BranchIcon />
          {health.branch}
        </span>
      ) : (
        <span className="git__warn">detached at {health.detachedAt}</span>
      )}
      {health.operation && <span className="git__warn">{health.operation} in progress</span>}
      {uncommitted > 0 && <span className="badge">{uncommitted} uncommitted</span>}
      {health.ahead > 0 && <span className="badge">{health.ahead} unpushed</span>}
      {health.notPushed && <span className="badge">not pushed</span>}
      {!health.hasRemote && <span className="git__quiet">no remote</span>}
      {isClean && <span className="git__clean">clean</span>}
    </div>
  );
}

function BranchIcon() {
  return (
    <svg
      width="11"
      height="11"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.2"
      strokeLinecap="round"
      aria-hidden="true"
    >
      <circle cx="6" cy="5" r="2.5" />
      <circle cx="6" cy="19" r="2.5" />
      <circle cx="18" cy="8" r="2.5" />
      <path d="M6 8v8M18 11c0 4-6 4-11 6" />
    </svg>
  );
}
