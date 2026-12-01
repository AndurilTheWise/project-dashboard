import { type Project, type ProjectHealth, needsAttention } from "../api/catalog";
import type { CardHandlers } from "./cardHandlers";
import { ProjectCard } from "./ProjectCard";
import type { StatusColumnDef } from "./statuses";

interface StatusColumnProps {
  column: StatusColumnDef;
  projects: readonly Project[];
  health: Readonly<Record<string, ProjectHealth>>;
  now: Date;
  handlers: CardHandlers;
}

export function StatusColumn({ column, projects, health, now, handlers }: StatusColumnProps) {
  const className = ["column", `status-${column.status}`, column.isQuiet ? "column--quiet" : ""]
    .filter(Boolean)
    .join(" ");
  const attention = projects.filter((p) => needsAttention(health[p.id])).length;

  return (
    <section className={className} aria-label={column.label}>
      <header className="column__head">
        <span className="status-mark" aria-hidden="true" />
        <h2 className="column__title">{column.label}</h2>
        <span className="column__count mono">{projects.length}</span>
        {attention > 0 && (
          <span className="column__attention">
            <span className="column__attention-mark" aria-hidden="true" />
            {attention} {attention === 1 ? "needs" : "need"} attention
          </span>
        )}
      </header>
      <div className="column__rule" aria-hidden="true" />
      <div className="column__cards">
        {projects.length === 0 && <p className="column__empty">Nothing here</p>}
        {projects.map((project) => (
          <ProjectCard
            key={project.id}
            project={project}
            health={health[project.id]}
            now={now}
            handlers={handlers}
          />
        ))}
      </div>
    </section>
  );
}
