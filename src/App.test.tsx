import { render, screen, within } from "@testing-library/react";
import { describe, expect, test } from "vitest";
import App from "./App";

describe("App shell", () => {
  test("shows the app title in the top bar", () => {
    render(<App />);

    expect(screen.getByRole("heading", { level: 1, name: "Project Dashboard" })).toBeInTheDocument();
  });

  test("shows the four Status columns in order", () => {
    render(<App />);

    const columns = screen.getAllByRole("region");
    expect(columns.map((c) => c.getAttribute("aria-label"))).toEqual([
      "Active",
      "Paused",
      "Done",
      "Abandoned",
    ]);
  });

  test("each empty column reads 'Nothing here' with a zero count", () => {
    render(<App />);

    for (const column of screen.getAllByRole("region")) {
      expect(within(column).getByText("Nothing here")).toBeInTheDocument();
      expect(within(column).getByText("0")).toBeInTheDocument();
    }
  });

  test("Done and Abandoned columns are visually quieter", () => {
    render(<App />);

    const quiet = screen
      .getAllByRole("region")
      .filter((c) => c.classList.contains("column--quiet"))
      .map((c) => c.getAttribute("aria-label"));
    expect(quiet).toEqual(["Done", "Abandoned"]);
  });
});
