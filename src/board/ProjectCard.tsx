import type { Project } from "../api/catalog";

interface ProjectCardProps {
  project: Project;
}

export function ProjectCard({ project }: ProjectCardProps) {
  return (
    <article className="card">
      <h3 className="card__name">{project.name}</h3>
      {project.description ? (
        <p className="card__desc" title={project.description}>
          {project.description}
        </p>
      ) : (
        <p className="card__desc card__desc--empty">No description</p>
      )}
    </article>
  );
}
