import { invoke } from "@tauri-apps/api/core";
import type { Board } from "./catalog";

/** What the Locate flow learns about a chosen folder. */
export interface FolderCheck {
  isRepo: boolean;
  branch: string | null;
}

/** Native folder picker; `null` when the owner cancels. */
export function pickFolder(): Promise<string | null> {
  return invoke<string | null>("pick_folder");
}

export function checkFolder(path: string): Promise<FolderCheck> {
  return invoke<FolderCheck>("check_folder", { path });
}

export function locateProject(id: string, path: string): Promise<Board> {
  return invoke<Board>("locate_project", { id, path });
}

export function removeProject(id: string): Promise<Board> {
  return invoke<Board>("remove_project", { id });
}
