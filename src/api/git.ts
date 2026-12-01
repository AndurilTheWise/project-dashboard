import { invoke } from "@tauri-apps/api/core";
import type { Board } from "./catalog";

/** Adds the Project's folder to git's global safe.directory list, then re-reads it. */
export function trustFolder(id: string): Promise<Board> {
  return invoke<Board>("trust_folder", { id });
}

/** Opens git's download page (a fixed URL held in Rust). */
export function openGitDownload(): Promise<void> {
  return invoke<void>("open_git_download");
}
