import "./board.css";
import { StatusColumn } from "./StatusColumn";
import { STATUS_COLUMNS } from "./statuses";

export function Board() {
  return (
    <main className="board">
      <div className="board__grid">
        {STATUS_COLUMNS.map((column) => (
          <StatusColumn key={column.status} column={column} count={0} />
        ))}
      </div>
    </main>
  );
}
