import { CardActions } from "../actions/CardActions";
import { type Project, type ProjectHealth, needsAttention } from "../api/catalog";
import { GitLine } from "./GitLine";
import { relativeTime } from "./relativeTime";

interface ProjectCardProps {
  project: Project;
  health: ProjectHealth | undefined;
  now: Date;
  onOpen: (id: string) => void;
}

export function ProjectCard({ project, health, now, onOpen }: ProjectCardProps) {
  const className = needsAttention(health) ? "card card--attention" : "card";

  return (
    <article className={className} data-project-id={project.id}>
      <div className="card__top">
        <h3 className="card__name">
          {/* The button's ::after covers the whole card, so a click anywhere opens the drawer. */}
          <button type="button" className="card__open" onClick={() => onOpen(project.id)}>
            {project.name}
          </button>
        </h3>
        {project.lastActivity && (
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
      {!project.missing && <CardActions projectId={project.id} />}
    </article>
  );
}
