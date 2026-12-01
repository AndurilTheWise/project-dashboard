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
  missing: boolean;
  missingSince: string | null;
  addedAt: string;
}

export function getCatalog(): Promise<Catalog> {
  return invoke<Catalog>("get_catalog");
}

export function rescan(): Promise<Catalog> {
  return invoke<Catalog>("rescan");
}

/** Tauri commands reject with the Rust error's message string; anything else is unexpected. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Something went wrong.";
}
