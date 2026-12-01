import { invoke } from "@tauri-apps/api/core";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, test, vi } from "vitest";
import App from "../App";
import type { Board, ProjectHealth } from "../api/catalog";
import { makeBoard, makeProject, repoHealth } from "../test/fixtures";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const mockInvoke = vi.mocked(invoke);

const project = makeProject({ id: "p_1", name: "Grain" });
const other = makeProject({ id: "p_2", name: "brainscans" });

function backend(initial: Board) {
  let board = initial;
  mockInvoke.mockImplementation(async (command: string, args?: unknown) => {
    switch (command) {
      case "get_board":
      case "rescan":
        return board;
      case "list_editors":
        return [];
      case "open_git_download":
        return null;
      case "trust_folder": {
        const { id } = args as { id: string };
        board = { ...board, health: { ...board.health, [id]: repoHealth() } };
        return board;
      }
      default:
        throw new Error(`unexpected command ${command}`);
    }
  });
}

function cardOf(name: string): HTMLElement {
  return screen.getByRole("button", { name }).closest("article") as HTMLElement;
}

async function renderWith(health: Record<string, ProjectHealth>) {
  const user = userEvent.setup();
  backend(makeBoard([project, other], health));
  render(<App />);
  await screen.findByRole("button", { name: "Grain" });
  return user;
}

async function openDrawer(user: ReturnType<typeof userEvent.setup>) {
  await user.click(screen.getByRole("button", { name: "Grain" }));
  return screen.findByRole("dialog", { name: "Grain" });
}

beforeEach(() => {
  mockInvoke.mockReset();
});

describe("git not installed", () => {
  test("one banner with a download link, and the board still lists every Project", async () => {
    const user = await renderWith({ p_1: { kind: "unavailable" }, p_2: { kind: "unavailable" } });

    const banner = screen.getByRole("status");
    expect(banner).toHaveTextContent("Git isn't installed, so git details are hidden.");
    expect(within(cardOf("Grain")).getByText("git unavailable")).toBeInTheDocument();
    expect(within(cardOf("brainscans")).getByText("git unavailable")).toBeInTheDocument();

    await user.click(within(banner).getByRole("button", { name: "Download git" }));
    expect(mockInvoke).toHaveBeenCalledWith("open_git_download");
  });

  test("no banner when git works", async () => {
    await renderWith({ p_1: repoHealth(), p_2: repoHealth() });

    expect(screen.queryByRole("status")).not.toBeInTheDocument();
  });
});

describe("owner mismatch (dubious ownership)", () => {
  const untrusted: ProjectHealth = { kind: "untrusted", message: "fatal: detected dubious ownership in repository" };

  test("the card says git refused the folder, with an attention border", async () => {
    await renderWith({ p_1: untrusted, p_2: repoHealth() });

    expect(within(cardOf("Grain")).getByText("Git refused to read this folder (owner mismatch)")).toBeInTheDocument();
    expect(cardOf("Grain")).toHaveClass("card--attention");
  });

  test("Trust this folder asks first, then re-reads git", async () => {
    const user = await renderWith({ p_1: untrusted, p_2: repoHealth() });
    const drawer = await openDrawer(user);

    expect(within(drawer).getByText(/another Windows user/)).toBeInTheDocument();
    await user.click(within(drawer).getByRole("button", { name: "Trust this folder" }));
    expect(mockInvoke).not.toHaveBeenCalledWith("trust_folder", expect.anything());
    expect(within(drawer).getByText(/safe\.directory/)).toBeInTheDocument();
    await user.click(within(drawer).getByRole("button", { name: "Yes, trust it" }));

    expect(mockInvoke).toHaveBeenCalledWith("trust_folder", { id: "p_1" });
    await waitFor(() => expect(within(drawer).getByText("Branch")).toBeInTheDocument());
    expect(within(cardOf("Grain")).queryByText(/owner mismatch/)).not.toBeInTheDocument();
  });

  test("Cancel backs out of trusting", async () => {
    const user = await renderWith({ p_1: untrusted, p_2: repoHealth() });
    const drawer = await openDrawer(user);

    await user.click(within(drawer).getByRole("button", { name: "Trust this folder" }));
    await user.click(within(drawer).getByRole("button", { name: "Cancel" }));

    expect(within(drawer).getByRole("button", { name: "Trust this folder" })).toBeInTheDocument();
    expect(mockInvoke).not.toHaveBeenCalledWith("trust_folder", expect.anything());
  });
});

describe("path too long", () => {
  test("the card says so and the drawer explains the fix without applying it", async () => {
    const user = await renderWith({
      p_1: { kind: "pathTooLong", message: "error: unable to create file: Filename too long" },
      p_2: repoHealth(),
    });

    expect(within(cardOf("Grain")).getByText("git error: path too long")).toBeInTheDocument();
    const drawer = await openDrawer(user);
    expect(within(drawer).getByText("git config --global core.longpaths true")).toBeInTheDocument();
  });
});

describe("other git errors", () => {
  test("the card shows 'git error' and the drawer shows git's message", async () => {
    const user = await renderWith({ p_1: { kind: "error", message: "git took too long to answer" }, p_2: repoHealth() });

    expect(within(cardOf("Grain")).getByText("git error")).toBeInTheDocument();
    expect(cardOf("Grain")).toHaveClass("card--attention");
    const drawer = await openDrawer(user);
    expect(within(drawer).getByText("git took too long to answer")).toBeInTheDocument();
  });
});
