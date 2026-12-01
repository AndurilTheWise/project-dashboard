/** Project Status values, matching the Rust `ProjectStatus` serde names. */
export type ProjectStatus = "active" | "paused" | "done" | "abandoned";

export interface StatusColumnDef {
  status: ProjectStatus;
  label: string;
  /** Done and Abandoned are visually quieter on the board. */
  isQuiet: boolean;
}

/** Board column order, left to right. */
export const STATUS_COLUMNS: readonly StatusColumnDef[] = [
  { status: "active", label: "Active", isQuiet: false },
  { status: "paused", label: "Paused", isQuiet: false },
  { status: "done", label: "Done", isQuiet: true },
  { status: "abandoned", label: "Abandoned", isQuiet: true },
];
