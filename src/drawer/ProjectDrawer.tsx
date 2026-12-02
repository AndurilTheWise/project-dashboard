import { useEffect, useId, useRef } from "react";
import { DrawerActions } from "../actions/DrawerActions";
import type { Project, ProjectHealth, ProjectPatch } from "../api/catalog";
import { relativeTime } from "../board/relativeTime";
import { shouldNudge } from "../board/nudge";
import { MissingPanel } from "../missing/MissingPanel";
import { Nudge } from "../nudge/Nudge";
import { STATUS_COLUMNS } from "../board/statuses";
import { DescriptionField } from "./DescriptionField";
import { DrawerCloseButton, DrawerShell } from "./DrawerShell";
import { GitDetails } from "./GitDetails";
import { StatusPicker } from "./StatusPicker";
import { TagEditor } from "./TagEditor";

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
    <DrawerShell
      labelledBy={titleId}
      backdropLabel="Close project details"
      className={`status-${project.status}`}
      onClose={onClose}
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
          <DrawerCloseButton buttonRef={closeButton} onClose={onClose} />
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
    </DrawerShell>
  );
}
