import { invoke } from "@tauri-apps/api/core";
import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, test, vi } from "vitest";
import App from "../App";
import type { Board, Project } from "../api/catalog";
import { makeBoard, makeProject, repoHealth } from "../test/fixtures";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const mockInvoke = vi.mocked(invoke);

interface Patch {
  status?: Project["status"];
  description?: string;
  tags?: string[];
}

/** A tiny in-memory backend that applies `update_project` patches like the Rust side. */
function fakeBackend(initial: Board) {
  let board = initial;
  mockInvoke.mockImplementation(async (command: string, args?: unknown) => {
    if (command === "get_board" || command === "rescan") return board;
    if (command === "list_editors") return [];
    if (command === "update_project") {
      const { id, patch } = args as { id: string; patch: Patch };
      board = {
        ...board,
        catalog: {
          ...board.catalog,
          projects: board.catalog.projects.map((p) =>
            p.id !== id
              ? p
              : {
                  ...p,
                  ...patch,
                  descriptionEdited: patch.description !== undefined ? true : p.descriptionEdited,
                },
          ),
        },
      };
      return board;
    }
    throw new Error(`unexpected command ${command}`);
  });
}

function updateCalls() {
  return mockInvoke.mock.calls.filter(([c]) => c === "update_project").map(([, a]) => a);
}

const brainscans = makeProject({
  id: "p_1",
  name: "brainscans",
  description: "Brain MRI Tumor Detection",
  tags: ["ml", "python"],
  path: "C:\\Users\\owner\\Desktop\\brainscans",
  lastActivity: new Date(Date.now() - 2 * 86_400_000).toISOString(),
});

async function openBrainscans() {
  const user = userEvent.setup();
  fakeBackend(
    makeBoard([brainscans], {
      p_1: repoHealth({ changed: 4, untracked: 5, ahead: 1, needsAttention: true }),
    }),
  );
  render(<App />);
  await user.click(await screen.findByRole("button", { name: "brainscans" }));
  const drawer = await screen.findByRole("dialog", { name: "brainscans" });
  return { user, drawer };
}

beforeEach(() => {
  mockInvoke.mockReset();
});

describe("Project detail drawer", () => {
  test("clicking a card opens the drawer with the Project's details", async () => {
    const { drawer } = await openBrainscans();

    expect(within(drawer).getByText("C:\\Users\\owner\\Desktop\\brainscans")).toBeInTheDocument();
    expect(within(drawer).getByRole("radio", { name: "Active" })).toBeChecked();
    expect(within(drawer).getByRole("textbox", { name: "Description" })).toHaveValue("Brain MRI Tumor Detection");
    expect(within(drawer).getByText("2 days ago")).toBeInTheDocument();
  });

  test("git health shows the changed/new split and the fetch hint", async () => {
    const { drawer } = await openBrainscans();

    expect(within(drawer).getByText("4 changed, 5 new")).toBeInTheDocument();
    expect(within(drawer).getByText("1 unpushed")).toBeInTheDocument();
    expect(within(drawer).getByText("origin/main")).toBeInTheDocument();
    expect(within(drawer).getByText("Compared with what this PC last fetched.")).toBeInTheDocument();
  });

  test("changing Status saves it and moves the card", async () => {
    const { user, drawer } = await openBrainscans();

    await user.click(within(drawer).getByRole("radio", { name: "Done" }));

    expect(updateCalls()).toContainEqual({ id: "p_1", patch: { status: "done" } });
    await waitFor(() =>
      expect(within(screen.getByRole("region", { name: "Done" })).getByText("brainscans")).toBeInTheDocument(),
    );
    expect(within(drawer).getByRole("radio", { name: "Done" })).toBeChecked();
  });

  test("an edited description saves when the field loses focus", async () => {
    const { user, drawer } = await openBrainscans();
    const field = within(drawer).getByRole("textbox", { name: "Description" });

    await user.clear(field);
    await user.type(field, "Tumour classifier");
    await user.tab();

    expect(updateCalls()).toContainEqual({ id: "p_1", patch: { description: "Tumour classifier" } });
  });

  test("leaving the description unchanged saves nothing", async () => {
    const { user, drawer } = await openBrainscans();

    await user.click(within(drawer).getByRole("textbox", { name: "Description" }));
    await user.tab();

    expect(updateCalls()).toHaveLength(0);
  });

  test("adding a Tag with Enter saves it trimmed, and duplicates are ignored", async () => {
    const { user, drawer } = await openBrainscans();
    const input = within(drawer).getByRole("textbox", { name: "Add tag" });

    await user.type(input, "  medical {Enter}");
    await user.type(input, "ML{Enter}");

    expect(updateCalls()).toEqual([{ id: "p_1", patch: { tags: ["ml", "python", "medical"] } }]);
    expect(input).toHaveValue("");
    expect(await within(drawer).findByText("medical")).toBeInTheDocument();
  });

  test("removing a Tag saves the rest", async () => {
    const { user, drawer } = await openBrainscans();

    await user.click(within(drawer).getByRole("button", { name: "Remove tag ml" }));

    expect(updateCalls()).toContainEqual({ id: "p_1", patch: { tags: ["python"] } });
  });

  test("Tags also show on the card", async () => {
    await openBrainscans();
    const card = within(screen.getByRole("region", { name: "Active" })).getByRole("article");

    expect(within(card).getByText("ml")).toBeInTheDocument();
    expect(within(card).getByText("python")).toBeInTheDocument();
  });

  test("Escape closes the drawer and returns focus to the card", async () => {
    const { user } = await openBrainscans();

    await user.keyboard("{Escape}");

    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    expect(screen.getByRole("button", { name: "brainscans" })).toHaveFocus();
  });

  test("the close button and the dimmed backdrop both close it", async () => {
    const { user, drawer } = await openBrainscans();
    await user.click(within(drawer).getByRole("button", { name: "Close" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "brainscans" }));
    await user.click(await screen.findByRole("button", { name: "Close project details" }));
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
  });

  test("the drawer opens from the keyboard and focuses inside", async () => {
    const user = userEvent.setup();
    fakeBackend(makeBoard([brainscans]));
    render(<App />);
    const cardButton = await screen.findByRole("button", { name: "brainscans" });

    cardButton.focus();
    await user.keyboard("{Enter}");

    const drawer = await screen.findByRole("dialog", { name: "brainscans" });
    expect(drawer).toContainElement(document.activeElement as HTMLElement);
  });

  test("Tab stays inside the drawer", async () => {
    const { user, drawer } = await openBrainscans();

    for (let i = 0; i < 20; i += 1) {
      await user.tab();
      expect(drawer).toContainElement(document.activeElement as HTMLElement);
    }
    await user.tab({ shift: true });
    expect(drawer).toContainElement(document.activeElement as HTMLElement);
  });

  test("a failed save shows the error", async () => {
    const { user, drawer } = await openBrainscans();
    mockInvoke.mockImplementation(async (command: string) => {
      if (command === "update_project") throw "tags can be at most 50 characters";
      return makeBoard([brainscans]);
    });

    await user.type(within(drawer).getByRole("textbox", { name: "Add tag" }), "x{Enter}");

    expect(await screen.findByRole("alert")).toHaveTextContent("tags can be at most 50 characters");
  });
});
