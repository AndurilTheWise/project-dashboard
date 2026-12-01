import "./board.css";
import type { Project, ProjectHealth } from "../api/catalog";
import type { CardHandlers } from "./cardHandlers";
import { StatusColumn } from "./StatusColumn";
import { type ProjectStatus, STATUS_COLUMNS } from "./statuses";

interface BoardProps {
  projects: readonly Project[];
  health: Readonly<Record<string, ProjectHealth>>;
  now: Date;
  handlers: CardHandlers;
}

/** Newest Last Activity first; Projects with no known activity go last, by name. */
function byActivity(a: Project, b: Project): number {
  if (a.lastActivity !== b.lastActivity) {
    if (a.lastActivity === null) return 1;
    if (b.lastActivity === null) return -1;
    return Date.parse(b.lastActivity) - Date.parse(a.lastActivity);
  }
  return a.name.localeCompare(b.name, undefined, { sensitivity: "base" });
}

function inColumn(projects: readonly Project[], status: ProjectStatus): Project[] {
  return projects.filter((p) => p.status === status).sort(byActivity);
}

export function Board({ projects, health, now, handlers }: BoardProps) {
  return (
    <main className="board">
      <div className="board__grid">
        {STATUS_COLUMNS.map((column) => (
          <StatusColumn
            key={column.status}
            column={column}
            projects={inColumn(projects, column.status)}
            health={health}
            now={now}
            handlers={handlers}
          />
        ))}
      </div>
    </main>
  );
}
