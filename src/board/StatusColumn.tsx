import type { Project } from "../api/catalog";
import { ProjectCard } from "./ProjectCard";
import type { StatusColumnDef } from "./statuses";

interface StatusColumnProps {
  column: StatusColumnDef;
  projects: readonly Project[];
}

export function StatusColumn({ column, projects }: StatusColumnProps) {
  const className = ["column", `status-${column.status}`, column.isQuiet ? "column--quiet" : ""]
    .filter(Boolean)
    .join(" ");

  return (
    <section className={className} aria-label={column.label}>
      <header className="column__head">
        <span className="status-mark" aria-hidden="true" />
        <h2 className="column__title">{column.label}</h2>
        <span className="column__count mono">{projects.length}</span>
      </header>
      <div className="column__rule" aria-hidden="true" />
      <div className="column__cards">
        {projects.length === 0 && <p className="column__empty">Nothing here</p>}
        {projects.map((project) => (
          <ProjectCard key={project.id} project={project} />
        ))}
      </div>
    </section>
  );
}
