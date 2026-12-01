import { type Project, type ProjectHealth, needsAttention } from "../api/catalog";
import { GitLine } from "./GitLine";
import { relativeTime } from "./relativeTime";

interface ProjectCardProps {
  project: Project;
  health: ProjectHealth | undefined;
  now: Date;
}

export function ProjectCard({ project, health, now }: ProjectCardProps) {
  const className = needsAttention(health) ? "card card--attention" : "card";

  return (
    <article className={className}>
      <div className="card__top">
        <h3 className="card__name">{project.name}</h3>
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
      <GitLine health={health} />
    </article>
  );
}
