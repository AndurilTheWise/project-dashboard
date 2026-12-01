import { render, screen } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { QuickActionsProvider } from "../actions/QuickActionsContext";
import type { ProjectHealth } from "../api/catalog";
import { makeProject, repoHealth } from "../test/fixtures";
import { ProjectCard } from "./ProjectCard";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(async () => []) }));

const NOW = new Date("2026-12-01T12:00:00Z");
const NO_OP = { onOpen: () => {}, onLocate: () => {}, onRemove: () => {}, onPatch: () => {} };

function renderCard(health?: ProjectHealth, lastActivity: string | null = "2026-11-29T12:00:00Z") {
  render(
    <QuickActionsProvider defaultEditorId="vscode">
      <ProjectCard project={makeProject({ lastActivity })} health={health} now={NOW} handlers={NO_OP} />
    </QuickActionsProvider>,
  );
  return screen.getByRole("article");
}

describe("ProjectCard", () => {
  test("shows Last Activity as relative time", () => {
    renderCard(repoHealth());

    expect(screen.getByText("2 days ago")).toBeInTheDocument();
  });

  test("no Last Activity yet shows no time", () => {
    renderCard(repoHealth(), null);

    expect(screen.queryByText(/ago|today/)).not.toBeInTheDocument();
  });

  test("a clean repo shows its branch and 'clean'", () => {
    const card = renderCard(repoHealth());

    expect(screen.getByText("main")).toBeInTheDocument();
    expect(screen.getByText("clean")).toBeInTheDocument();
    expect(card).not.toHaveClass("card--attention");
  });

  test("uncommitted counts changed plus new files, with an attention border", () => {
    const card = renderCard(repoHealth({ changed: 4, untracked: 5, needsAttention: true }));

    expect(screen.getByText("9 uncommitted")).toBeInTheDocument();
    expect(screen.queryByText("clean")).not.toBeInTheDocument();
    expect(card).toHaveClass("card--attention");
  });

  test("unpushed commits show a badge", () => {
    renderCard(repoHealth({ ahead: 1, changed: 1, needsAttention: true }));

    expect(screen.getByText("1 uncommitted")).toBeInTheDocument();
    expect(screen.getByText("1 unpushed")).toBeInTheDocument();
  });

  test("a local-only repo shows a quiet 'no remote' and is not clean", () => {
    const card = renderCard(repoHealth({ hasRemote: false, upstream: null }));

    expect(screen.getByText("no remote")).toBeInTheDocument();
    expect(screen.queryByText("clean")).not.toBeInTheDocument();
    expect(card).not.toHaveClass("card--attention");
  });

  test("a never-pushed branch shows 'not pushed'", () => {
    renderCard(repoHealth({ upstream: null, notPushed: true, needsAttention: true }));

    expect(screen.getByText("not pushed")).toBeInTheDocument();
  });

  test("detached HEAD replaces the branch name", () => {
    renderCard(repoHealth({ branch: null, detachedAt: "a1b2c3d", needsAttention: true }));

    expect(screen.getByText("detached at a1b2c3d")).toBeInTheDocument();
  });

  test("a merge in progress is shown", () => {
    renderCard(repoHealth({ operation: "merge", needsAttention: true }));

    expect(screen.getByText("merge in progress")).toBeInTheDocument();
  });

  test("a non-repo folder says so", () => {
    renderCard({ kind: "notRepo" });

    expect(screen.getByText("not a git repo")).toBeInTheDocument();
  });

  test("a git failure shows 'git error' with the message as a tooltip", () => {
    renderCard({ kind: "error", message: "git took too long to answer" });

    expect(screen.getByText("git error")).toHaveAttribute("title", "git took too long to answer");
  });

  test("before the first scan there is no git line", () => {
    renderCard(undefined);

    expect(screen.queryByText("clean")).not.toBeInTheDocument();
    expect(screen.queryByText("main")).not.toBeInTheDocument();
  });
});
