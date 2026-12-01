import "./board.css";
import type { Project } from "../api/catalog";
import { StatusColumn } from "./StatusColumn";
import { type ProjectStatus, STATUS_COLUMNS } from "./statuses";

interface BoardProps {
  projects: readonly Project[];
}

const byName = (a: Project, b: Project): number =>
  a.name.localeCompare(b.name, undefined, { sensitivity: "base" });

/** Projects of one Status, ordered by name (Last Activity ordering arrives with git health, #15). */
function inColumn(projects: readonly Project[], status: ProjectStatus): Project[] {
  return projects.filter((p) => p.status === status).sort(byName);
}

export function Board({ projects }: BoardProps) {
  return (
    <main className="board">
      <div className="board__grid">
        {STATUS_COLUMNS.map((column) => (
          <StatusColumn
            key={column.status}
            column={column}
            projects={inColumn(projects, column.status)}
          />
        ))}
      </div>
    </main>
  );
}
