import { invoke } from "@tauri-apps/api/core";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, test, vi } from "vitest";
import App from "../App";
import type { Board } from "../api/catalog";
import { makeBoard, makeProject } from "../test/fixtures";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const mockInvoke = vi.mocked(invoke);

const DAY = 86_400_000;
const stale = makeProject({
  id: "p_1",
  name: "Grain",
  lastActivity: new Date(Date.now() - 213 * DAY).toISOString(),
});
const fresh = makeProject({
  id: "p_2",
  name: "brainscans",
  lastActivity: new Date(Date.now() - 2 * DAY).toISOString(),
});

function backend(initial: Board) {
  let board = initial;
  mockInvoke.mockImplementation(async (command: string, args?: unknown) => {
    if (command === "get_board" || command === "rescan") return board;
    if (command === "list_editors") return [];
    if (command === "update_project") {
      const { id, patch } = args as { id: string; patch: { status?: string; dismissSuggestion?: boolean } };
      board = {
        ...board,
        catalog: {
          ...board.catalog,
          projects: board.catalog.projects.map((p) => {
            if (p.id !== id) return p;
            return {
              ...p,
              status: (patch.status as typeof p.status) ?? p.status,
              suggestionDismissedAt: patch.dismissSuggestion ? new Date().toISOString() : p.suggestionDismissedAt,
            };
          }),
        },
      };
      return board;
    }
    throw new Error(`unexpected command ${command}`);
  });
}

function cardOf(name: string): HTMLElement {
  return screen.getByRole("button", { name }).closest("article") as HTMLElement;
}

const NUDGE = "No activity in 90+ days. Pause?";

beforeEach(() => {
  mockInvoke.mockReset();
});

describe("90-day nudge on cards", () => {
  test("shows only on the stale Active card", async () => {
    backend(makeBoard([stale, fresh]));
    render(<App />);
    await screen.findByRole("button", { name: "Grain" });

    expect(within(cardOf("Grain")).getByText(NUDGE)).toBeInTheDocument();
    expect(within(cardOf("brainscans")).queryByText(NUDGE)).not.toBeInTheDocument();
  });

  test("Pause moves the card to Paused", async () => {
    const user = userEvent.setup();
    backend(makeBoard([stale]));
    render(<App />);
    await screen.findByRole("button", { name: "Grain" });

    await user.click(within(cardOf("Grain")).getByRole("button", { name: "Pause" }));

    expect(mockInvoke).toHaveBeenCalledWith("update_project", { id: "p_1", patch: { status: "paused" } });
    await waitFor(() =>
      expect(within(screen.getByRole("region", { name: "Paused" })).getByText("Grain")).toBeInTheDocument(),
    );
    expect(screen.queryByText(NUDGE)).not.toBeInTheDocument();
  });

  test("Keep active dismisses the nudge and keeps the card Active", async () => {
    const user = userEvent.setup();
    backend(makeBoard([stale]));
    render(<App />);
    await screen.findByRole("button", { name: "Grain" });

    await user.click(within(cardOf("Grain")).getByRole("button", { name: "Keep active" }));

    expect(mockInvoke).toHaveBeenCalledWith("update_project", { id: "p_1", patch: { dismissSuggestion: true } });
    await waitFor(() => expect(screen.queryByText(NUDGE)).not.toBeInTheDocument());
    expect(within(screen.getByRole("region", { name: "Active" })).getByText("Grain")).toBeInTheDocument();
  });
});

describe("90-day nudge in the drawer", () => {
  test("appears above the Status picker and works the same way", async () => {
    const user = userEvent.setup();
    backend(makeBoard([stale]));
    render(<App />);
    await user.click(await screen.findByRole("button", { name: "Grain" }));
    const drawer = await screen.findByRole("dialog", { name: "Grain" });

    expect(within(drawer).getByText(NUDGE)).toBeInTheDocument();
    await user.click(within(drawer).getByRole("button", { name: "Pause" }));

    expect(mockInvoke).toHaveBeenCalledWith("update_project", { id: "p_1", patch: { status: "paused" } });
    await waitFor(() => expect(within(drawer).getByRole("radio", { name: "Paused" })).toBeChecked());
    expect(within(drawer).queryByText(NUDGE)).not.toBeInTheDocument();
  });
});
