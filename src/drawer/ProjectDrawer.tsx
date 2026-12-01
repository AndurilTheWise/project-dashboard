import "./drawer.css";
import { type KeyboardEvent, useEffect, useId, useRef } from "react";
import { DrawerActions } from "../actions/DrawerActions";
import type { Project, ProjectHealth, ProjectPatch } from "../api/catalog";
import { relativeTime } from "../board/relativeTime";
import { shouldNudge } from "../board/nudge";
import { MissingPanel } from "../missing/MissingPanel";
import { Nudge } from "../nudge/Nudge";
import { STATUS_COLUMNS } from "../board/statuses";
import { DescriptionField } from "./DescriptionField";
import { GitDetails } from "./GitDetails";
import { StatusPicker } from "./StatusPicker";
import { TagEditor } from "./TagEditor";

const FOCUSABLE = 'button:not([disabled]), input:not([disabled]), textarea:not([disabled]), [href], [tabindex]:not([tabindex="-1"])';

/** Keeps Tab and Shift+Tab cycling inside the drawer. */
function trapTab(e: KeyboardEvent<HTMLElement>): void {
  const focusable = Array.from(e.currentTarget.querySelectorAll<HTMLElement>(FOCUSABLE));
  if (focusable.length === 0) return;
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (e.shiftKey && document.activeElement === first) {
    e.preventDefault();
    last.focus();
  } else if (!e.shiftKey && document.activeElement === last) {
    e.preventDefault();
    first.focus();
  }
}

interface ProjectDrawerProps {
  project: Project;
  health: ProjectHealth | undefined;
  now: Date;
  defaultEditorId: string;
  onUpdate: (patch: ProjectPatch) => void;
  /** Start the Locate flow right away (opened from a Missing card's Locate…). */
  autoLocate: boolean;
  onLocate: (path: string) => Promise<string | null>;
  onRemove: () => void;
  onTrust: () => Promise<string | null>;
  onClose: () => void;
}

/** Detail drawer for one Project (docs/spec.md §6.2). Edits save immediately. */
export function ProjectDrawer({
  project,
  health,
  now,
  defaultEditorId,
  onUpdate,
  autoLocate,
  onLocate,
  onRemove,
  onTrust,
  onClose,
}: ProjectDrawerProps) {
  const titleId = useId();
  const closeButton = useRef<HTMLButtonElement>(null);
  const statusLabel = STATUS_COLUMNS.find((c) => c.status === project.status)?.label ?? project.status;

  useEffect(() => {
    closeButton.current?.focus();
  }, []);

  return (
    <div className="drawer-layer">
      <button type="button" className="drawer__backdrop" aria-label="Close project details" onClick={onClose} />
      <aside
        className={`drawer status-${project.status}`}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            onClose();
          } else if (e.key === "Tab") {
            trapTab(e);
          }
        }}
      >
        <header className="drawer__head">
          <div className="drawer__heading">
            <h2 id={titleId} className="drawer__title">
              {project.name}
            </h2>
            <div className="drawer__meta">
              <span className="status-mark" aria-hidden="true" />
              <span className="drawer__status">{statusLabel}</span>
              {project.lastActivity && (
                <span>
                  Last Activity <span>{relativeTime(project.lastActivity, now)}</span>
                </span>
              )}
            </div>
          </div>
          <button ref={closeButton} type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
              <path d="M6 6l12 12M18 6 6 18" />
            </svg>
          </button>
        </header>

        <div className="drawer__body">
          {project.missing && (
            <MissingPanel path={project.path} autoLocate={autoLocate} onLocate={onLocate} onRemove={onRemove} />
          )}
          <div className="drawer__field">
            <h3 className="drawer__section-title">Project Status</h3>
            {shouldNudge(project, now) && (
              <Nudge
                size="md"
                onPause={() => onUpdate({ status: "paused" })}
                onKeepActive={() => onUpdate({ dismissSuggestion: true })}
              />
            )}
            <StatusPicker value={project.status} onChange={(status) => onUpdate({ status })} />
          </div>
          <DescriptionField
            key={project.id}
            value={project.description}
            onSave={(description) => onUpdate({ description })}
          />
          <TagEditor tags={project.tags} onChange={(tags) => onUpdate({ tags })} />
          {!project.missing && (
            <>
              <GitDetails health={health} onTrust={onTrust} />
              <div className="drawer__field">
                <h3 className="drawer__section-title">Folder</h3>
                <p className="drawer__path mono">{project.path}</p>
              </div>
            </>
          )}
        </div>
        {!project.missing && <DrawerActions projectId={project.id} defaultEditorId={defaultEditorId} />}
      </aside>
    </div>
  );
}
