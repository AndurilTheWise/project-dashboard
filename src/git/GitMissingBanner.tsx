import { openGitDownload } from "../api/git";

/** Shown once when git isn't installed; the board keeps working (docs/spec.md §5.5). */
export function GitMissingBanner() {
  return (
    <div className="info-banner" role="status">
      <span className="info-banner__mark" aria-hidden="true" />
      <span className="info-banner__text">Git isn't installed, so git details are hidden.</span>
      <button type="button" className="btn btn-sm" onClick={() => void openGitDownload().catch(() => {})}>
        Download git
      </button>
    </div>
  );
}
