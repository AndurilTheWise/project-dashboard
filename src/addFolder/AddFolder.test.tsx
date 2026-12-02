import { invoke } from "@tauri-apps/api/core";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, test, vi } from "vitest";
import App from "../App";
import type { Board, Project } from "../api/catalog";
import { makeBoard, makeProject, repoHealth } from "../test/fixtures";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const mockInvoke = vi.mocked(invoke);

const PLAIN = "C:\\Users\\owner\\Desktop\\bilişim sistemleri analizi ve tasarımı";
const GRAIN = "C:\\Users\\owner\\Desktop\\Grain";

const grain = makeProject({ id: "p_grain", name: "Grain", path: GRAIN, lastActivity: "2026-11-30T12:00:00Z" });

interface Options {
  picked?: string | null;
  addError?: string;
}

/** Fake backend: `add_folder` adds a hand-added Project, or returns the one already at that path. */
function backend(initial: Board, opts: Options = {}) {
  let board = initial;
  const { picked = PLAIN, addError } = opts;
  const added: string[] = [];
  mockInvoke.mockImplementation(async (command: string, args?: unknown) => {
    const a = (args ?? {}) as { path?: string };
    switch (command) {
      case "get_board":
      case "rescan":
        return board;
      case "list_editors":
        return [];
      case "pick_folder":
        return picked;
      case "add_folder": {
        if (addError) throw addError;
        const path = a.path ?? "";
        added.push(path);
        const existing = board.catalog.projects.find((p) => p.path.toLowerCase() === path.toLowerCase());
        if (existing) return { board, projectId: existing.id };
        const project: Project = makeProject({
          id: "p_new",
          path,
          name: path.split("\\").pop() ?? path,
          origin: "manual",
          scanRootId: null,
          lastActivity: new Date().toISOString(),
        });
        board = {
          catalog: { ...board.catalog, projects: [...board.catalog.projects, project] },
          health: { ...board.health, p_new: { kind: "notRepo" } },
        };
        return { board, projectId: "p_new" };
      }
      default:
        throw new Error(`unexpected command ${command}`);
    }
  });
  return { added };
}

async function setup(opts: Options = {}) {
  const user = userEvent.setup();
  const calls = backend(makeBoard([grain], { p_grain: repoHealth() }), opts);
  render(<App />);
  await screen.findByRole("button", { name: "Grain" });
  return { user, ...calls };
}

function cardOf(name: string): HTMLElement {
  return screen.getByRole("button", { name }).closest("article") as HTMLElement;
}

describe("+ Add folder", () => {
  test("adds a plain folder as a card that says it isn't a git repo", async () => {
    const { user, added } = await setup();

    await user.click(screen.getByRole("button", { name: "+ Add folder" }));

    const name = await screen.findByRole("button", { name: "bilişim sistemleri analizi ve tasarımı" });
    expect(added).toEqual([PLAIN]);
    const card = cardOf("bilişim sistemleri analizi ve tasarımı");
    expect(within(card).getByText("not a git repo")).toBeInTheDocument();
    expect(within(card).getByText("today")).toBeInTheDocument();
    await waitFor(() => expect(name).toHaveFocus());
    expect(screen.getByText("2 Projects")).toBeInTheDocument();
  });

  test("cancelling the folder picker changes nothing", async () => {
    const { user, added } = await setup({ picked: null });

    await user.click(screen.getByRole("button", { name: "+ Add folder" }));

    await waitFor(() => expect(mockInvoke).toHaveBeenCalledWith("pick_folder"));
    expect(added).toEqual([]);
    expect(screen.getByText("1 Project")).toBeInTheDocument();
  });

  test("a folder already on the board focuses its card instead of adding a copy", async () => {
    const { user } = await setup({ picked: GRAIN.toUpperCase() });

    await user.click(screen.getByRole("button", { name: "+ Add folder" }));

    await waitFor(() => expect(screen.getByRole("button", { name: "Grain" })).toHaveFocus());
    expect(screen.getAllByRole("button", { name: "Grain" })).toHaveLength(1);
    expect(screen.getByText("1 Project")).toBeInTheDocument();
  });

  test("clears a search that would hide the added card", async () => {
    const { user } = await setup();
    await user.type(screen.getByRole("searchbox"), "grain");

    await user.click(screen.getByRole("button", { name: "+ Add folder" }));

    expect(await screen.findByRole("button", { name: "bilişim sistemleri analizi ve tasarımı" })).toBeInTheDocument();
    expect(screen.getByRole("searchbox")).toHaveValue("");
  });

  test("shows why a folder couldn't be added", async () => {
    const { user } = await setup({ addError: "that folder doesn't exist" });

    await user.click(screen.getByRole("button", { name: "+ Add folder" }));

    expect(await screen.findByText(/that folder doesn't exist/)).toBeInTheDocument();
  });
});
