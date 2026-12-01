import { invoke } from "@tauri-apps/api/core";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, test, vi } from "vitest";
import App from "../App";
import type { Board } from "../api/catalog";
import { makeBoard, makeProject } from "../test/fixtures";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const mockInvoke = vi.mocked(invoke);

const EDITORS = [
  { id: "vscode", name: "VS Code" },
  { id: "cursor", name: "Cursor" },
  { id: "antigravity", name: "Antigravity" },
  { id: "visualstudio", name: "Visual Studio" },
];

function backend(board: Board, fail: Record<string, string> = {}) {
  mockInvoke.mockImplementation(async (command: string) => {
    if (command in fail) throw fail[command];
    if (command === "get_board" || command === "rescan") return board;
    if (command === "list_editors") return EDITORS;
    if (["open_in_editor", "open_in_explorer", "open_terminal"].includes(command)) return null;
    throw new Error(`unexpected command ${command}`);
  });
}

const present = makeProject({ id: "p_1", name: "brainscans" });
const missing = makeProject({ id: "p_2", name: "old_portfolio", missing: true });

function card(name: string): HTMLElement {
  const button = screen.getByRole("button", { name });
  return button.closest("article") as HTMLElement;
}

beforeEach(() => {
  mockInvoke.mockReset();
});

describe("Quick actions on cards", () => {
  test("the card toolbar opens the default editor, Explorer, and a terminal", async () => {
    const user = userEvent.setup();
    backend(makeBoard([present]));
    render(<App />);
    await screen.findByRole("button", { name: "brainscans" });
    const toolbar = within(card("brainscans"));

    await user.click(await toolbar.findByRole("button", { name: "Open in VS Code" }));
    await user.click(toolbar.getByRole("button", { name: "Open in Explorer" }));
    await user.click(toolbar.getByRole("button", { name: "Open terminal here" }));

    expect(mockInvoke).toHaveBeenCalledWith("open_in_editor", { id: "p_1" });
    expect(mockInvoke).toHaveBeenCalledWith("open_in_explorer", { id: "p_1" });
    expect(mockInvoke).toHaveBeenCalledWith("open_terminal", { id: "p_1" });
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  test("a Missing Project's card has no quick actions", async () => {
    backend(makeBoard([missing]));
    render(<App />);
    await screen.findByRole("button", { name: "old_portfolio" });

    expect(within(card("old_portfolio")).queryByRole("button", { name: /Open/ })).not.toBeInTheDocument();
  });

  test("a failed launch shows a short message offering another editor", async () => {
    const user = userEvent.setup();
    backend(makeBoard([present]), { open_in_editor: "VS Code wasn't found on this PC" });
    render(<App />);
    await screen.findByRole("button", { name: "brainscans" });

    await user.click(await within(card("brainscans")).findByRole("button", { name: "Open in VS Code" }));

    const toast = await screen.findByRole("alert");
    expect(toast).toHaveTextContent("VS Code wasn't found on this PC");
    expect(toast).toHaveTextContent("Open with");
  });

  test("successful launches show nothing", async () => {
    const user = userEvent.setup();
    backend(makeBoard([present]));
    render(<App />);
    await screen.findByRole("button", { name: "brainscans" });

    await user.click(await within(card("brainscans")).findByRole("button", { name: "Open terminal here" }));

    await waitFor(() => expect(mockInvoke).toHaveBeenCalledWith("open_terminal", { id: "p_1" }));
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});

describe("Quick actions in the drawer", () => {
  async function openDrawer(board: Board) {
    const user = userEvent.setup();
    backend(board);
    render(<App />);
    await user.click(await screen.findByRole("button", { name: board.catalog.projects[0].name }));
    return { user, drawer: await screen.findByRole("dialog") };
  }

  test("the footer opens the default editor, Explorer, and a terminal", async () => {
    const { user, drawer } = await openDrawer(makeBoard([present]));

    await user.click(await within(drawer).findByRole("button", { name: "Open in VS Code" }));
    await user.click(within(drawer).getByRole("button", { name: "Open in Explorer" }));
    await user.click(within(drawer).getByRole("button", { name: "Open terminal here" }));

    expect(mockInvoke).toHaveBeenCalledWith("open_in_editor", { id: "p_1" });
    expect(mockInvoke).toHaveBeenCalledWith("open_in_explorer", { id: "p_1" });
    expect(mockInvoke).toHaveBeenCalledWith("open_terminal", { id: "p_1" });
  });

  test("Open with lists the other editors and opens the chosen one", async () => {
    const { user, drawer } = await openDrawer(makeBoard([present]));

    await user.click(await within(drawer).findByRole("button", { name: "Open with" }));
    const menu = within(drawer).getByRole("menu");
    expect(within(menu).getAllByRole("menuitem").map((i) => i.textContent)).toEqual([
      "Cursor",
      "Antigravity",
      "Visual Studio",
    ]);

    await user.click(within(menu).getByRole("menuitem", { name: "Cursor" }));

    expect(mockInvoke).toHaveBeenCalledWith("open_in_editor", { id: "p_1", editor: "cursor" });
    expect(within(drawer).queryByRole("menu")).not.toBeInTheDocument();
  });

  test("Escape closes the Open with menu before the drawer", async () => {
    const { user, drawer } = await openDrawer(makeBoard([present]));
    await user.click(await within(drawer).findByRole("button", { name: "Open with" }));

    await user.keyboard("{Escape}");

    expect(within(drawer).queryByRole("menu")).not.toBeInTheDocument();
    expect(screen.getByRole("dialog")).toBeInTheDocument();
  });

  test("a Missing Project's drawer has no quick actions", async () => {
    const { drawer } = await openDrawer(makeBoard([missing]));

    expect(within(drawer).queryByRole("button", { name: /Open in|Open terminal|Open with/ })).not.toBeInTheDocument();
  });
});
