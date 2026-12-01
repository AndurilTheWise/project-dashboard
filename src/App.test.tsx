import { invoke } from "@tauri-apps/api/core";
import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import App from "./App";
import type { Board } from "./api/catalog";
import { makeBoard, makeProject, repoHealth } from "./test/fixtures";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const mockInvoke = vi.mocked(invoke);

/** Routes `get_board` and `rescan` to the given results. */
function backend(initial: Board, scanned: Board | Promise<Board> = initial) {
  mockInvoke.mockImplementation(async (command: string) => {
    if (command === "get_board") return initial;
    if (command === "rescan") return scanned;
    if (command === "list_editors") return [];
    throw new Error(`unexpected command ${command}`);
  });
}

function column(label: string): HTMLElement {
  return screen.getByRole("region", { name: label });
}

beforeEach(() => {
  mockInvoke.mockReset();
});

afterEach(() => {
  vi.restoreAllMocks();
});

describe("App shell", () => {
  test("shows the app title and the four Status columns in order", async () => {
    backend(makeBoard());
    render(<App />);

    expect(screen.getByRole("heading", { level: 1, name: "Project Dashboard" })).toBeInTheDocument();
    expect(screen.getAllByRole("region").map((c) => c.getAttribute("aria-label"))).toEqual([
      "Active",
      "Paused",
      "Done",
      "Abandoned",
    ]);
    await waitFor(() => expect(mockInvoke).toHaveBeenCalledWith("rescan"));
  });

  test("Done and Abandoned columns are visually quieter", async () => {
    backend(makeBoard());
    render(<App />);

    const quiet = screen
      .getAllByRole("region")
      .filter((c) => c.classList.contains("column--quiet"))
      .map((c) => c.getAttribute("aria-label"));
    expect(quiet).toEqual(["Done", "Abandoned"]);
    await waitFor(() => expect(mockInvoke).toHaveBeenCalledWith("rescan"));
  });

  test("empty columns read 'Nothing here' with a zero count", async () => {
    backend(makeBoard());
    render(<App />);

    await waitFor(() => expect(screen.getByRole("button", { name: "Refresh" })).toBeEnabled());
    for (const region of screen.getAllByRole("region")) {
      expect(within(region).getByText("Nothing here")).toBeInTheDocument();
      expect(within(region).getByText("0")).toBeInTheDocument();
    }
  });
});

describe("Projects on the board", () => {
  test("renders Catalog Projects as cards in their Status column", async () => {
    backend(
      makeBoard([
        makeProject({ id: "p_1", name: "brainscans", description: "Brain MRI Tumor Detection" }),
        makeProject({ id: "p_2", name: "f1_project", status: "done" }),
      ]),
    );
    render(<App />);

    const active = column("Active");
    expect(await within(active).findByText("brainscans")).toBeInTheDocument();
    expect(within(active).getByText("Brain MRI Tumor Detection")).toBeInTheDocument();
    expect(within(column("Done")).getByText("f1_project")).toBeInTheDocument();
    expect(within(column("Done")).getByText("No description")).toBeInTheDocument();
    expect(screen.getByText("2 Projects")).toBeInTheDocument();
  });

  test("the startup scan replaces the board with what it found", async () => {
    backend(makeBoard(), makeBoard([makeProject({ name: "Grain" })]));
    render(<App />);

    expect(await within(column("Active")).findByText("Grain")).toBeInTheDocument();
  });

  test("cards are ordered newest Last Activity first, unknown last", async () => {
    backend(
      makeBoard([
        makeProject({ id: "p_1", name: "scroll", lastActivity: "2026-11-28T10:00:00Z" }),
        makeProject({ id: "p_2", name: "brainscans", lastActivity: "2026-11-29T10:00:00Z" }),
        makeProject({ id: "p_3", name: "Grain", lastActivity: null }),
        makeProject({ id: "p_4", name: "leetcode", lastActivity: "2026-02-10T10:00:00Z" }),
      ]),
    );
    render(<App />);

    await within(column("Active")).findByText("scroll");
    const names = within(column("Active"))
      .getAllByRole("article")
      .map((card) => within(card).getByRole("heading").textContent);
    expect(names).toEqual(["brainscans", "scroll", "leetcode", "Grain"]);
  });

  test("column header counts Projects that need attention", async () => {
    backend(
      makeBoard(
        [
          makeProject({ id: "p_1", name: "brainscans" }),
          makeProject({ id: "p_2", name: "Minspend" }),
          makeProject({ id: "p_3", name: "scroll" }),
        ],
        {
          p_1: repoHealth({ changed: 9, needsAttention: true }),
          p_2: repoHealth({ ahead: 1, needsAttention: true }),
          p_3: repoHealth(),
        },
      ),
    );
    render(<App />);

    expect(await within(column("Active")).findByText("2 need attention")).toBeInTheDocument();
    expect(within(column("Paused")).queryByText(/need/)).not.toBeInTheDocument();
  });

  test("git health appears on cards", async () => {
    backend(
      makeBoard([makeProject({ id: "p_1", name: "brainscans" })], {
        p_1: repoHealth({ changed: 4, untracked: 5, needsAttention: true }),
      }),
    );
    render(<App />);

    expect(await screen.findByText("9 uncommitted")).toBeInTheDocument();
  });
});

describe("Refresh", () => {
  test("shows progress while scanning and cannot run twice", async () => {
    let finish: (b: Board) => void = () => {};
    const pending = new Promise<Board>((resolve) => {
      finish = resolve;
    });
    backend(makeBoard(), pending);
    render(<App />);

    const button = await screen.findByRole("button", { name: "Scanning…" });
    expect(button).toBeDisabled();

    await act(async () => finish(makeBoard([makeProject({ name: "scroll" })])));

    expect(await screen.findByRole("button", { name: "Refresh" })).toBeEnabled();
    expect(mockInvoke.mock.calls.filter(([c]) => c === "rescan")).toHaveLength(1);
  });

  test("clicking Refresh rescans and updates the board", async () => {
    const user = userEvent.setup();
    backend(makeBoard());
    render(<App />);
    const button = await screen.findByRole("button", { name: "Refresh" });
    await waitFor(() => expect(button).toBeEnabled());

    backend(makeBoard(), makeBoard([makeProject({ name: "Minspend" })]));
    await user.click(button);

    expect(await within(column("Active")).findByText("Minspend")).toBeInTheDocument();
  });
});

describe("Errors", () => {
  test("a Catalog that can't be read shows a message and does not scan", async () => {
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_editors") return [];
      if (command === "get_board") throw "the Catalog file is not valid JSON; it was left untouched";
      return makeBoard();
    });
    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent("the Catalog file is not valid JSON");
    expect(mockInvoke).not.toHaveBeenCalledWith("rescan");
  });

  test("a failed scan keeps the board and shows the error", async () => {
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "list_editors") return [];
      if (command === "get_board") return makeBoard([makeProject({ name: "brainscans" })]);
      throw "couldn't read or write the Catalog: access denied";
    });
    render(<App />);

    expect(await screen.findByRole("alert")).toHaveTextContent("access denied");
    expect(within(column("Active")).getByText("brainscans")).toBeInTheDocument();
  });
});
