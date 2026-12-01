import { invoke } from "@tauri-apps/api/core";

/** An editor found on this PC. Paths stay in Rust; the UI only knows ids and names. */
export interface Editor {
  id: string;
  name: string;
}

export function listEditors(): Promise<Editor[]> {
  return invoke<Editor[]>("list_editors");
}

/** Opens a Project in `editor`, or in the default editor when omitted. */
export function openInEditor(id: string, editor?: string): Promise<void> {
  return invoke<void>("open_in_editor", editor ? { id, editor } : { id });
}

export function openInExplorer(id: string): Promise<void> {
  return invoke<void>("open_in_explorer", { id });
}

export function openTerminal(id: string): Promise<void> {
  return invoke<void>("open_terminal", { id });
}
