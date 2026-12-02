import type { Board, Catalog, Project, ProjectHealth, RepoHealth } from "../api/catalog";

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
    statusEdited: false,
    missing: false,
    missingSince: null,
    lastActivity: null,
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

export function makeBoard(projects: Project[] = [], health: Record<string, ProjectHealth> = {}): Board {
  return { catalog: makeCatalog(projects), health };
}

export function repoHealth(overrides: Partial<RepoHealth> = {}): RepoHealth {
  return {
    kind: "repo",
    branch: "main",
    detachedAt: null,
    operation: null,
    changed: 0,
    untracked: 0,
    ahead: 0,
    upstream: "origin/main",
    hasRemote: true,
    notPushed: false,
    needsAttention: false,
    ...overrides,
  };
}
