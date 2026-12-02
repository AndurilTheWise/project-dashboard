import { invoke } from "@tauri-apps/api/core";
import type { ProjectStatus } from "../board/statuses";

/** Mirrors the Rust `Catalog` (src-tauri/src/catalog/model.rs), as serialised to JSON. */
export interface Catalog {
  schemaVersion: number;
  settings: Settings;
  scanRoots: ScanRoot[];
  ignoredPaths: string[];
  projects: Project[];
}

export interface Settings {
  defaultEditor: string;
  terminalProfile: string | null;
  rescanOnStartup: boolean;
}

export interface ScanRoot {
  id: string;
  path: string;
  addedAt: string;
  builtIn: boolean;
}

export type Origin = "discovered" | "manual";

export interface Project {
  id: string;
  path: string;
  name: string;
  origin: Origin;
  scanRootId: string | null;
  status: ProjectStatus;
  tags: string[];
  description: string;
  descriptionEdited: boolean;
  suggestionDismissedAt: string | null;
  /** The owner changed the Status at least once. */
  statusEdited: boolean;
  missing: boolean;
  missingSince: string | null;
  /** Last known Last Activity (ISO 8601), cached between scans. */
  lastActivity: string | null;
  addedAt: string;
}

/** Mirrors the Rust `RepoHealth` (src-tauri/src/scan/health.rs). */
export interface RepoHealth {
  kind: "repo";
  branch: string | null;
  detachedAt: string | null;
  operation: "merge" | "rebase" | null;
  changed: number;
  untracked: number;
  ahead: number;
  upstream: string | null;
  hasRemote: boolean;
  notPushed: boolean;
  needsAttention: boolean;
}

/** Derived, never-stored facts about a Project's folder. */
export type ProjectHealth =
  | RepoHealth
  | { kind: "notRepo" }
  | { kind: "missing" }
  | { kind: "error"; message: string }
  /** git refused the folder: it belongs to another Windows user. */
  | { kind: "untrusted"; message: string }
  /** git hit Windows' path length limit. */
  | { kind: "pathTooLong"; message: string }
  | { kind: "unavailable" };

/** What the board renders: the Catalog plus health keyed by Project id. */
export interface Board {
  catalog: Catalog;
  health: Record<string, ProjectHealth>;
}

export function needsAttention(health: ProjectHealth | undefined): boolean {
  switch (health?.kind) {
    case "repo":
      return health.needsAttention;
    case "error":
    case "untrusted":
    case "pathTooLong":
      return true;
    default:
      return false;
  }
}

export function getBoard(): Promise<Board> {
  return invoke<Board>("get_board");
}

export function rescan(): Promise<Board> {
  return invoke<Board>("rescan");
}

/** Owner edits to one Project; omitted fields stay as they are. */
export interface ProjectPatch {
  status?: ProjectStatus;
  description?: string;
  tags?: string[];
  /** "Keep active" on the 90-day nudge; the backend records the time. */
  dismissSuggestion?: boolean;
}

export function updateProject(id: string, patch: ProjectPatch): Promise<Board> {
  return invoke<Board>("update_project", { id, patch });
}

/** Tauri commands reject with the Rust error's message string; anything else is unexpected. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Something went wrong.";
}
