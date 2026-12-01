import { invoke } from "@tauri-apps/api/core";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, test, vi } from "vitest";
import App from "../App";
import { makeBoard, makeProject } from "../test/fixtures";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
const mockInvoke = vi.mocked(invoke);

const board = makeBoard([
  makeProject({ id: "p_1", name: "brainscans", description: "Brain MRI Tumor Detection", tags: ["vision"] }),
  makeProject({ id: "p_2", name: "f1_project", status: "done", tags: ["data"] }),
  makeProject({ id: "p_3", name: "bilişim sistemleri analizi ve tasarımı", tags: ["okul"] }),
  makeProject({ id: "p_4", name: "premier_league_predictor", status: "done", tags: ["vision"] }),
]);

function column(label: string): HTMLElement {
  return screen.getByRole("region", { name: label });
}

async function setup() {
  const user = userEvent.setup();
  mockInvoke.mockImplementation(async (command: string) => {
    if (command === "get_board" || command === "rescan") return board;
    if (command === "list_editors") return [];
    throw new Error(`unexpected command ${command}`);
  });
  render(<App />);
  await screen.findByRole("button", { name: "brainscans" });
  return { user, search: screen.getByRole("searchbox", { name: "Search Projects" }) };
}

beforeEach(() => {
  mockInvoke.mockReset();
});

describe("Search", () => {
  test("filters every column as you type, and counts follow", async () => {
    const { user, search } = await setup();

    await user.type(search, "vision");

    expect(within(column("Active")).getByText("brainscans")).toBeInTheDocument();
    expect(within(column("Active")).queryByText(/bilişim/)).not.toBeInTheDocument();
    expect(within(column("Done")).getByText("premier_league_predictor")).toBeInTheDocument();
    expect(within(column("Done")).queryByText("f1_project")).not.toBeInTheDocument();
    expect(within(column("Active")).getByText("1")).toBeInTheDocument();
    expect(within(column("Done")).getByText("1")).toBeInTheDocument();
  });

  test("finds the Turkish-named Project, even typed without Turkish letters", async () => {
    const { user, search } = await setup();

    await user.type(search, "bilisim");

    expect(within(column("Active")).getByText(/bilişim/)).toBeInTheDocument();
    expect(within(column("Active")).queryByText("brainscans")).not.toBeInTheDocument();
  });

  test("no matches replaces the board with a message and Clear search", async () => {
    const { user, search } = await setup();

    await user.type(search, "kubernetes");

    expect(screen.getByRole("heading", { name: "No projects match “kubernetes”" })).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Active" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Clear search" }));

    expect(search).toHaveValue("");
    expect(within(column("Active")).getByText("brainscans")).toBeInTheDocument();
  });

  test("Escape in the search box clears it", async () => {
    const { user, search } = await setup();
    await user.type(search, "ml");

    await user.keyboard("{Escape}");

    expect(search).toHaveValue("");
    expect(within(column("Done")).getByText("f1_project")).toBeInTheDocument();
  });

  test("the Project count in the top bar stays the total", async () => {
    const { user, search } = await setup();

    await user.type(search, "ml");

    expect(screen.getByText("4 Projects")).toBeInTheDocument();
  });
});
