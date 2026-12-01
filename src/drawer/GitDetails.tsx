import type { ReactNode } from "react";
import type { ProjectHealth, RepoHealth } from "../api/catalog";
import { TrustFolder } from "../git/TrustFolder";

interface GitDetailsProps {
  health: ProjectHealth | undefined;
  /** "Trust this folder"; resolves to an error message, or `null` on success. */
  onTrust: () => Promise<string | null>;
}

/** Git health rows in the drawer (docs/spec.md §6.2). */
export function GitDetails({ health, onTrust }: GitDetailsProps) {
  return (
    <div className="drawer__field">
      <h3 className="drawer__section-title">Git health</h3>
      <GitBody health={health} onTrust={onTrust} />
    </div>
  );
}

function GitBody({ health, onTrust }: GitDetailsProps) {
  switch (health?.kind) {
    case "repo":
      return <RepoRows health={health} />;
    case "notRepo":
      return <p className="git-box git-box--plain mono">not a git repo</p>;
    case "error":
      return (
        <div className="git-problem">
          <p className="git-problem__title">git error</p>
          <p className="git-problem__message mono">{health.message}</p>
        </div>
      );
    case "untrusted":
      return <TrustFolder onTrust={onTrust} />;
    case "pathTooLong":
      return (
        <div className="git-problem">
          <p className="git-problem__title">git error: path too long</p>
          <p className="drawer__hint">
            Some files in this repo have paths longer than Windows allows by default. Turning on long paths for git
            fixes it. Run this once in a terminal:
          </p>
          <p className="git-problem__command mono">git config --global core.longpaths true</p>
          <p className="git-problem__message mono">{health.message}</p>
        </div>
      );
    case "unavailable":
      return <p className="git-box git-box--plain mono">git isn't installed</p>;
    case "missing":
      return <p className="git-box git-box--plain mono">folder not found</p>;
    default:
      return <p className="git-box git-box--plain mono">Reading git…</p>;
  }
}

function RepoRows({ health }: { health: RepoHealth }) {
  const branch = health.branch ?? `detached at ${health.detachedAt}`;
  const upstream = health.upstream ?? (health.notPushed ? "not pushed" : "no remote");
  const uncommitted = health.changed + health.untracked;

  return (
    <>
      <dl className="git-box">
        <Row label="Branch">
          {branch}
          {health.operation && <span className="git__warn"> · {health.operation} in progress</span>}
        </Row>
        <Row label="Upstream">{upstream}</Row>
        <Row label="Uncommitted changes">
          {uncommitted > 0 ? (
            <span className="badge">
              {health.changed} changed, {health.untracked} new
            </span>
          ) : (
            "none"
          )}
        </Row>
        <Row label="Unpushed commits">
          {health.ahead > 0 ? (
            <span className="badge">{health.ahead} unpushed</span>
          ) : health.upstream ? (
            "none"
          ) : (
            "no upstream to compare"
          )}
        </Row>
      </dl>
      {health.upstream && <p className="drawer__hint">Compared with what this PC last fetched.</p>}
    </>
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="git-box__row">
      <dt>{label}</dt>
      <dd className="mono">{children}</dd>
    </div>
  );
}
