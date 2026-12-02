import { invoke } from "@tauri-apps/api/core";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, test, vi } from "vitest";
import App from "../App";
import type { Board, Project, ScanRoot } from "../api/catalog";
import { makeBoard, makeProject } from "../test/fixtures";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const mockInvoke = vi.mocked(invoke);

const DESKTOP: ScanRoot = {
  id: "sr_desktop",
  path: "C:\\Users\\owner\\Desktop",
  addedAt: "2026-12-01T10:00:00Z",
  builtIn: true,
};
const GITHUB = "D:\\Kod\\GitHub";

interface Options {
  addRootError?: string;
}

interface Patch {
  defaultEditor?: string;
  terminalProfile?: string;
}

/** Fake backend applying Settings commands roughly like the Rust side. */
function backend(initial: Board, opts: Options = {}) {
  let board = initial;
  mockInvoke.mockImplementation(async (command: string, args?: unknown) => {
    const a = (args ?? {}) as { path?: string; id?: string; patch?: Patch };
    switch (command) {
      case "get_board":
      case "rescan":
        return board;
      case "list_editors":
        return [
          { id: "vscode", name: "VS Code" },
          { id: "cursor", name: "Cursor" },
        ];
      case "terminal_options":
        return { hasWindowsTerminal: true, profiles: ["Windows PowerShell", "Command Prompt", "Git Bash"] };
      case "pick_folder":
        return GITHUB;
      case "add_scan_root": {
        if (opts.addRootError) throw opts.addRootError;
        const root: ScanRoot = { id: "sr_new", path: a.path ?? "", addedAt: "2026-12-02T10:00:00Z", builtIn: false };
        const found: Project = makeProject({ id: "p_leet", name: "leetcode", scanRootId: "sr_new" });
        board = {
          ...board,
          catalog: {
            ...board.catalog,
            scanRoots: [...board.catalog.scanRoots, root],
            projects: [...board.catalog.projects, found],
          },
        };
        return board;
      }
      case "remove_scan_root":
        board = {
          ...board,
          catalog: {
            ...board.catalog,
            scanRoots: board.catalog.scanRoots.filter((r) => r.id !== a.id),
            projects: board.catalog.projects.filter((p) => p.scanRootId !== a.id),
          },
        };
        return board;
      case "update_settings": {
        const patch = a.patch ?? {};
        const settings = board.catalog.settings;
        board = {
          ...board,
          catalog: {
            ...board.catalog,
            settings: {
              ...settings,
              defaultEditor: patch.defaultEditor ?? settings.defaultEditor,
              terminalProfile:
                patch.terminalProfile === undefined ? settings.terminalProfile : patch.terminalProfile || null,
            },
          },
        };
        return board;
      }
      case "open_catalog_folder":
        return null;
      default:
        throw new Error(`unexpected command ${command}`);
    }
  });
}

async function openSettings(opts: Options = {}) {
  const user = userEvent.setup();
  const grain = makeProject({ id: "p_grain", name: "Grain", scanRootId: "sr_desktop" });
  const start = makeBoard([grain]);
  backend({ ...start, catalog: { ...start.catalog, scanRoots: [DESKTOP] } }, opts);
  render(<App />);
  await screen.findByRole("button", { name: "Grain" });
  await user.click(screen.getByRole("button", { name: "Settings" }));
  const dialog = await screen.findByRole("dialog", { name: "Settings" });
  return { user, dialog };
}

describe("Settings drawer", () => {
  test("lists the Scan Roots, marking built-in ones", async () => {
    const { dialog } = await openSettings();

    const roots = within(dialog).getByRole("list", { name: "Scan Roots" });
    expect(within(roots).getByText(DESKTOP.path)).toBeInTheDocument();
    expect(within(roots).getByText("Built-in")).toBeInTheDocument();
  });

  test("adding a Scan Root lists it and its repos join the board", async () => {
    const { user, dialog } = await openSettings();

    await user.click(within(dialog).getByRole("button", { name: "+ Add Scan Root" }));

    const roots = within(dialog).getByRole("list", { name: "Scan Roots" });
    expect(await within(roots).findByText(GITHUB)).toBeInTheDocument();
    expect(mockInvoke).toHaveBeenCalledWith("add_scan_root", { path: GITHUB });
    expect(screen.getByRole("button", { name: "leetcode" })).toBeInTheDocument();
  });

  test("shows why a Scan Root couldn't be added", async () => {
    const { user, dialog } = await openSettings({ addRootError: "that folder is already a Scan Root" });

    await user.click(within(dialog).getByRole("button", { name: "+ Add Scan Root" }));

    expect(await within(dialog).findByRole("alert")).toHaveTextContent("that folder is already a Scan Root");
  });

  test("removing a Scan Root asks first, then removes it", async () => {
    const { user, dialog } = await openSettings();
    const roots = within(dialog).getByRole("list", { name: "Scan Roots" });

    await user.click(within(roots).getByRole("button", { name: `Remove ${DESKTOP.path}` }));
    expect(mockInvoke).not.toHaveBeenCalledWith("remove_scan_root", expect.anything());
    expect(within(dialog).getByText(/Projects you edited stay/)).toBeInTheDocument();
    await user.click(within(roots).getByRole("button", { name: "Yes, remove" }));

    await waitFor(() => expect(within(roots).queryByText(DESKTOP.path)).not.toBeInTheDocument());
    expect(mockInvoke).toHaveBeenCalledWith("remove_scan_root", { id: "sr_desktop" });
  });

  test("choosing a default editor saves it", async () => {
    const { user, dialog } = await openSettings();
    const editors = await within(dialog).findByRole("radiogroup", { name: "Default editor" });
    expect(within(editors).getByRole("radio", { name: "VS Code" })).toBeChecked();

    await user.click(within(editors).getByRole("radio", { name: "Cursor" }));

    await waitFor(() => expect(within(editors).getByRole("radio", { name: "Cursor" })).toBeChecked());
    expect(mockInvoke).toHaveBeenCalledWith("update_settings", { patch: { defaultEditor: "cursor" } });
  });

  test("choosing a Terminal profile saves it, and the default clears it", async () => {
    const { user, dialog } = await openSettings();
    const terminal = await within(dialog).findByRole("combobox", { name: "Terminal profile" });
    await within(terminal).findByRole("option", { name: "Git Bash" });

    await user.selectOptions(terminal, "Git Bash");
    await waitFor(() => expect(terminal).toHaveValue("Git Bash"));
    await user.selectOptions(terminal, "Windows Terminal default");

    expect(mockInvoke).toHaveBeenCalledWith("update_settings", { patch: { terminalProfile: "Git Bash" } });
    expect(mockInvoke).toHaveBeenCalledWith("update_settings", { patch: { terminalProfile: "" } });
    await waitFor(() => expect(terminal).toHaveValue(""));
  });

  test("Open Catalog folder asks Rust to open it", async () => {
    const { user, dialog } = await openSettings();

    await user.click(within(dialog).getByRole("button", { name: "Open Catalog folder" }));

    expect(mockInvoke).toHaveBeenCalledWith("open_catalog_folder");
  });

  test("Escape closes the drawer and returns focus to the Settings button", async () => {
    const { user } = await openSettings();

    await user.keyboard("{Escape}");

    expect(screen.queryByRole("dialog", { name: "Settings" })).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Settings" })).toHaveFocus();
  });
});
