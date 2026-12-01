import type { StatusColumnDef } from "./statuses";

interface StatusColumnProps {
  column: StatusColumnDef;
  count: number;
}

export function StatusColumn({ column, count }: StatusColumnProps) {
  const className = [
    "column",
    `status-${column.status}`,
    column.isQuiet ? "column--quiet" : "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <section className={className} aria-label={column.label}>
      <header className="column__head">
        <span className="status-mark" aria-hidden="true" />
        <h2 className="column__title">{column.label}</h2>
        <span className="column__count mono">{count}</span>
      </header>
      <div className="column__rule" aria-hidden="true" />
      <div className="column__cards">
        {count === 0 && <p className="column__empty">Nothing here</p>}
      </div>
    </section>
  );
}
