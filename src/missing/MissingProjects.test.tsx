import { invoke } from "@tauri-apps/api/core";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, test, vi } from "vitest";
import App from "../App";
import type { Board, Project } from "../api/catalog";
import { makeBoard, makeProject, repoHealth } from "../test/fixtures";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const mockInvoke = vi.mocked(invoke);

const OLD_PATH = "C:\\Users\\owner\\Projects\\old_portfolio";
const NEW_PATH = "D:\\Archive\\old_portfolio";

const missing = makeProject({
  id: "p_1",
  name: "old_portfolio",
  path: OLD_PATH,
  status: "paused",
  tags: ["web"],
  missing: true,
  lastActivity: "2025-06-01T12:00:00Z",
});

interface Options {
  picked?: string | null;
  check?: { isRepo: boolean; branch: string | null } | string;
  locateError?: string;
}

function backend(initial: Board, opts: Options = {}) {
  let board = initial;
  const { picked = NEW_PATH, check = { isRepo: true, branch: "main" }, locateError } = opts;
  mockInvoke.mockImplementation(async (command: string, args?: unknown) => {
    const a = (args ?? {}) as { id?: string; path?: string };
    switch (command) {
      case "get_board":
      case "rescan":
        return board;
      case "list_editors":
        return [];
      case "pick_folder":
        return picked;
      case "check_folder":
        if (typeof check === "string") throw check;
        return check;
      case "locate_project":
        if (locateError) throw locateError;
        board = {
          catalog: {
            ...board.catalog,
            projects: board.catalog.projects.map((p): Project =>
              p.id === a.id ? { ...p, path: a.path ?? p.path, missing: false } : p,
            ),
          },
          health: { ...board.health, [a.id ?? ""]: repoHealth() },
        };
        return board;
      case "remove_project":
        board = {
          ...board,
          catalog: { ...board.catalog, projects: board.catalog.projects.filter((p) => p.id !== a.id) },
        };
        return board;
      default:
        throw new Error(`unexpected command ${command}`);
    }
  });
}

function cardOf(name: string): HTMLElement {
  return screen.getByRole("button", { name }).closest("article") as HTMLElement;
}

async function setup(opts: Options = {}) {
  const user = userEvent.setup();
  backend(makeBoard([missing], { p_1: { kind: "missing" } }), opts);
  render(<App />);
  await screen.findByRole("button", { name: "old_portfolio" });
  return { user, card: cardOf("old_portfolio") };
}

beforeEach(() => {
  mockInvoke.mockReset();
});

describe("Missing card", () => {
  test("is flagged with a dashed red border, a badge, and its old path", async () => {
    const { card } = await setup();

    expect(card).toHaveClass("card--missing");
    expect(within(card).getByText("Missing")).toBeInTheDocument();
    expect(within(card).getByText(OLD_PATH)).toBeInTheDocument();
    expect(within(card).queryByText(/ago/)).not.toBeInTheDocument();
    expect(within(screen.getByRole("region", { name: "Paused" })).getByText("old_portfolio")).toBeInTheDocument();
  });

  test("Remove asks first, then takes the Project off the board", async () => {
    const { user, card } = await setup();

    await user.click(within(card).getByRole("button", { name: "Remove" }));
    expect(mockInvoke).not.toHaveBeenCalledWith("remove_project", expect.anything());
    await user.click(within(card).getByRole("button", { name: "Yes, remove" }));

    expect(mockInvoke).toHaveBeenCalledWith("remove_project", { id: "p_1" });
    await waitFor(() => expect(screen.queryByText("old_portfolio")).not.toBeInTheDocument());
  });

  test("Keep cancels a Remove", async () => {
    const { user, card } = await setup();

    await user.click(within(card).getByRole("button", { name: "Remove" }));
    await user.click(within(card).getByRole("button", { name: "Keep" }));

    expect(within(card).getByRole("button", { name: "Remove" })).toBeInTheDocument();
    expect(mockInvoke).not.toHaveBeenCalledWith("remove_project", expect.anything());
  });

  test("Locate… opens the drawer and the folder picker", async () => {
    const { user, card } = await setup();

    await user.click(within(card).getByRole("button", { name: "Locate…" }));

    const drawer = await screen.findByRole("dialog", { name: "old_portfolio" });
    expect(mockInvoke).toHaveBeenCalledWith("pick_folder");
    expect(await within(drawer).findByText("Folder found. It is a git repo on branch main.")).toBeInTheDocument();
  });
});

describe("Missing panel in the drawer", () => {
  async function openDrawer(opts: Options = {}) {
    const ctx = await setup(opts);
    await ctx.user.click(screen.getByRole("button", { name: "old_portfolio" }));
    const drawer = await screen.findByRole("dialog", { name: "old_portfolio" });
    return { ...ctx, drawer };
  }

  test("explains the problem and offers Locate… and Remove", async () => {
    const { drawer } = await openDrawer();

    expect(within(drawer).getByText("This folder is no longer where it used to be")).toBeInTheDocument();
    expect(within(drawer).getByText("Remove only takes it off the dashboard. Nothing on disk is changed.")).toBeInTheDocument();
    expect(within(drawer).getByRole("button", { name: "Locate…" })).toBeInTheDocument();
  });

  test("Locate → Use this folder moves the Project and keeps its data", async () => {
    const { user, drawer } = await openDrawer();

    await user.click(within(drawer).getByRole("button", { name: "Locate…" }));
    expect(await within(drawer).findByText(NEW_PATH)).toBeInTheDocument();
    expect(within(drawer).getByText("Status, Tags and description stay with the Project.")).toBeInTheDocument();
    expect(mockInvoke).toHaveBeenCalledWith("check_folder", { path: NEW_PATH });
    await user.click(within(drawer).getByRole("button", { name: "Use this folder" }));

    expect(mockInvoke).toHaveBeenCalledWith("locate_project", { id: "p_1", path: NEW_PATH });
    await waitFor(() => expect(cardOf("old_portfolio")).not.toHaveClass("card--missing"));
    expect(within(drawer).queryByText("This folder is no longer where it used to be")).not.toBeInTheDocument();
    expect(within(drawer).getByText(NEW_PATH)).toBeInTheDocument();
  });

  test("a plain folder is described as not a git repo", async () => {
    const { user, drawer } = await openDrawer({ check: { isRepo: false, branch: null } });

    await user.click(within(drawer).getByRole("button", { name: "Locate…" }));

    expect(await within(drawer).findByText("Folder found. It is not a git repo.")).toBeInTheDocument();
  });

  test("cancelling the picker changes nothing", async () => {
    const { user, drawer } = await openDrawer({ picked: null });

    await user.click(within(drawer).getByRole("button", { name: "Locate…" }));

    await waitFor(() => expect(mockInvoke).toHaveBeenCalledWith("pick_folder"));
    expect(mockInvoke).not.toHaveBeenCalledWith("check_folder", expect.anything());
    expect(within(drawer).getByRole("button", { name: "Locate…" })).toBeInTheDocument();
  });

  test("Cancel after choosing a folder goes back without saving", async () => {
    const { user, drawer } = await openDrawer();
    await user.click(within(drawer).getByRole("button", { name: "Locate…" }));
    await within(drawer).findByText(NEW_PATH);

    await user.click(within(drawer).getByRole("button", { name: "Cancel" }));

    expect(within(drawer).queryByText(NEW_PATH)).not.toBeInTheDocument();
    expect(mockInvoke).not.toHaveBeenCalledWith("locate_project", expect.anything());
  });

  test("a folder that can't be used shows why", async () => {
    const { user, drawer } = await openDrawer({ check: "that folder doesn't exist" });

    await user.click(within(drawer).getByRole("button", { name: "Locate…" }));

    expect(await within(drawer).findByRole("alert")).toHaveTextContent("that folder doesn't exist");
  });

  test("a refused Locate shows the reason", async () => {
    const { user, drawer } = await openDrawer({ locateError: 'that folder is already in the dashboard as "brainscans"' });
    await user.click(within(drawer).getByRole("button", { name: "Locate…" }));
    await within(drawer).findByText(NEW_PATH);

    await user.click(within(drawer).getByRole("button", { name: "Use this folder" }));

    expect(await within(drawer).findByRole("alert")).toHaveTextContent("already in the dashboard");
  });

  test("Remove in the drawer asks first, then closes it", async () => {
    const { user, drawer } = await openDrawer();

    await user.click(within(drawer).getByRole("button", { name: "Remove" }));
    await user.click(within(drawer).getByRole("button", { name: "Yes, remove" }));

    expect(mockInvoke).toHaveBeenCalledWith("remove_project", { id: "p_1" });
    await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());
  });
});
