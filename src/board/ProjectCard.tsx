import { CardActions } from "../actions/CardActions";
import { type Project, type ProjectHealth, needsAttention } from "../api/catalog";
import { CardMissing } from "../missing/CardMissing";
import { Nudge } from "../nudge/Nudge";
import type { CardHandlers } from "./cardHandlers";
import { GitLine } from "./GitLine";
import { shouldNudge } from "./nudge";
import { relativeTime } from "./relativeTime";

interface ProjectCardProps {
  project: Project;
  health: ProjectHealth | undefined;
  now: Date;
  handlers: CardHandlers;
}

export function ProjectCard({ project, health, now, handlers }: ProjectCardProps) {
  const className = project.missing
    ? "card card--missing"
    : needsAttention(health)
      ? "card card--attention"
      : "card";

  return (
    <article className={className} data-project-id={project.id}>
      <div className="card__top">
        <h3 className="card__name">
          {/* The button's ::after covers the whole card, so a click anywhere opens the drawer. */}
          <button type="button" className="card__open" onClick={() => handlers.onOpen(project.id)}>
            {project.name}
          </button>
        </h3>
        {project.missing && <span className="badge badge--missing">Missing</span>}
        {!project.missing && project.lastActivity && (
          <span className="card__when" title={project.lastActivity}>
            {relativeTime(project.lastActivity, now)}
          </span>
        )}
      </div>
      {project.description ? (
        <p className="card__desc" title={project.description}>
          {project.description}
        </p>
      ) : (
        <p className="card__desc card__desc--empty">No description</p>
      )}
      {project.tags.length > 0 && (
        <div className="card__tags">
          {project.tags.map((tag) => (
            <span key={tag} className="chip">
              {tag}
            </span>
          ))}
        </div>
      )}
      <GitLine health={health} />
      {shouldNudge(project, now) && (
        <Nudge
          onPause={() => handlers.onPatch(project.id, { status: "paused" })}
          onKeepActive={() => handlers.onPatch(project.id, { dismissSuggestion: true })}
        />
      )}
      {project.missing ? (
        <CardMissing
          path={project.path}
          onLocate={() => handlers.onLocate(project.id)}
          onRemove={() => handlers.onRemove(project.id)}
        />
      ) : (
        <CardActions projectId={project.id} />
      )}
    </article>
  );
}
