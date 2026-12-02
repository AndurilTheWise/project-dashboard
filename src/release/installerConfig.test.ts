// @vitest-environment node
/// <reference types="node" />
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, test } from "vitest";

/** Reads a file relative to the repo root (vitest runs from there). */
const read = (path: string): string => readFileSync(resolve(process.cwd(), path), "utf8");

/** The Tauri config that `npm run package` builds the Windows installer from (docs/spec.md §9). */
const config = JSON.parse(read("src-tauri/tauri.conf.json"));
const pkg = JSON.parse(read("package.json"));
const cargo = read("src-tauri/Cargo.toml");

describe("Windows installer", () => {
  test("builds only the NSIS installer", () => {
    expect(config.bundle.active).toBe(true);
    expect(config.bundle.targets).toEqual(["nsis"]);
  });

  test("installs per user, so no admin prompt", () => {
    expect(config.bundle.windows.nsis.installMode).toBe("currentUser");
  });

  test("uses the app's own name and icon", () => {
    expect(config.productName).toBe("Project Dashboard");
    expect(config.bundle.icon).toContain("icons/icon.ico");
    expect(config.bundle.windows.nsis.installerIcon).toBe("icons/icon.ico");
  });

  test("keeps the identifier the Catalog folder is named after", () => {
    // %APPDATA%\com.projectdashboard.app holds catalog.json; changing this would orphan it.
    expect(config.identifier).toBe("com.projectdashboard.app");
  });

  test("has no auto-updater and doesn't start with Windows", () => {
    expect(config.plugins?.updater).toBeUndefined();
    expect(config.bundle.createUpdaterArtifacts ?? false).toBe(false);
    expect(cargo).not.toMatch(/tauri-plugin-(updater|autostart)/);
  });

  test("one command builds it", () => {
    expect(pkg.scripts.package).toBe("tauri build");
  });
});
