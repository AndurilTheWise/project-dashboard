import { invoke } from "@tauri-apps/api/core";
import type { Board } from "./catalog";

/** The board after "+ Add folder", and which Project's card to focus. */
export interface AddedFolder {
  board: Board;
  projectId: string;
}

/** Adds a folder as a hand-added Project, or finds the one already at that path. */
export function addFolder(path: string): Promise<AddedFolder> {
  return invoke<AddedFolder>("add_folder", { path });
}
