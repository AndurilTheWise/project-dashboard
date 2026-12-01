import { describe, expect, test } from "vitest";
import { relativeTime } from "./relativeTime";

const NOW = new Date("2026-12-01T12:00:00Z");
const daysAgo = (d: number): string => new Date(NOW.getTime() - d * 86_400_000).toISOString();

describe("relativeTime", () => {
  test.each([
    [0, "today"],
    [0.5, "today"],
    [1, "yesterday"],
    [2, "2 days ago"],
    [29, "29 days ago"],
    [30, "1 month ago"],
    [61, "2 months ago"],
    [213, "7 months ago"],
    [364, "12 months ago"],
    [365, "1 year ago"],
    [840, "2.3 years ago"],
  ])("%s days → %s", (days, expected) => {
    expect(relativeTime(daysAgo(days), NOW)).toBe(expected);
  });

  test("a time slightly in the future (clock skew) reads as today", () => {
    expect(relativeTime(daysAgo(-0.1), NOW)).toBe("today");
  });

  test("an unparseable timestamp gives an empty string", () => {
    expect(relativeTime("not a date", NOW)).toBe("");
  });
});
