import type { Catalog, Project } from "../api/catalog";

export function makeProject(overrides: Partial<Project> = {}): Project {
  return {
    id: "p_1",
    path: "C:\\Users\\owner\\Desktop\\brainscans",
    name: "brainscans",
    origin: "discovered",
    scanRootId: "sr_desktop",
    status: "active",
    tags: [],
    description: "",
    descriptionEdited: false,
    suggestionDismissedAt: null,
    missing: false,
    missingSince: null,
    addedAt: "2026-12-01T10:00:00Z",
    ...overrides,
  };
}

export function makeCatalog(projects: Project[] = []): Catalog {
  return {
    schemaVersion: 1,
    settings: { defaultEditor: "vscode", terminalProfile: null, rescanOnStartup: true },
    scanRoots: [],
    ignoredPaths: [],
    projects,
  };
}
