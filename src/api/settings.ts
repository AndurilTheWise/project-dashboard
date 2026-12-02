import { invoke } from "@tauri-apps/api/core";
import type { Board } from "./catalog";

/** Settings the owner may change; omitted fields stay as they are. */
export interface SettingsPatch {
  defaultEditor?: string;
  /** A Windows Terminal profile name; "" means "Windows Terminal default". */
  terminalProfile?: string;
}

/** Mirrors the Rust `TerminalOptions` (src-tauri/src/launch/actions.rs). */
export interface TerminalOptions {
  hasWindowsTerminal: boolean;
  /** Terminal profile names, plus "Git Bash" when Git is installed. */
  profiles: string[];
}

/** Adds a Scan Root and scans it. */
export function addScanRoot(path: string): Promise<Board> {
  return invoke<Board>("add_scan_root", { path });
}

/** Removes a Scan Root; edited Projects stay as hand-added. */
export function removeScanRoot(id: string): Promise<Board> {
  return invoke<Board>("remove_scan_root", { id });
}

export function updateSettings(patch: SettingsPatch): Promise<Board> {
  return invoke<Board>("update_settings", { patch });
}

export function terminalOptions(): Promise<TerminalOptions> {
  return invoke<TerminalOptions>("terminal_options");
}

export function openCatalogFolder(): Promise<void> {
  return invoke<void>("open_catalog_folder");
}
