import { describe, expect, test } from "vitest";
import { makeProject } from "../test/fixtures";
import { shouldNudge } from "./nudge";

const NOW = new Date("2026-12-01T12:00:00Z");
const daysAgo = (d: number): string => new Date(NOW.getTime() - d * 86_400_000).toISOString();

describe("shouldNudge", () => {
  test("an Active Project untouched for 90+ days is nudged", () => {
    expect(shouldNudge(makeProject({ lastActivity: daysAgo(90) }), NOW)).toBe(true);
    expect(shouldNudge(makeProject({ lastActivity: daysAgo(213) }), NOW)).toBe(true);
  });

  test("recent activity is not nudged", () => {
    expect(shouldNudge(makeProject({ lastActivity: daysAgo(89) }), NOW)).toBe(false);
  });

  test("only Active Projects are nudged", () => {
    for (const status of ["paused", "done", "abandoned"] as const) {
      expect(shouldNudge(makeProject({ status, lastActivity: daysAgo(300) }), NOW)).toBe(false);
    }
  });

  test("Missing Projects and unknown activity are never nudged", () => {
    expect(shouldNudge(makeProject({ missing: true, lastActivity: daysAgo(300) }), NOW)).toBe(false);
    expect(shouldNudge(makeProject({ lastActivity: null }), NOW)).toBe(false);
  });

  test("Keep active hides it for 90 days counted from the dismissal", () => {
    const old = { lastActivity: daysAgo(300) };

    expect(shouldNudge(makeProject({ ...old, suggestionDismissedAt: daysAgo(30) }), NOW)).toBe(false);
    expect(shouldNudge(makeProject({ ...old, suggestionDismissedAt: daysAgo(89) }), NOW)).toBe(false);
    expect(shouldNudge(makeProject({ ...old, suggestionDismissedAt: daysAgo(90) }), NOW)).toBe(true);
  });

  test("activity after a dismissal restarts the count from that activity", () => {
    const project = makeProject({ suggestionDismissedAt: daysAgo(200), lastActivity: daysAgo(10) });

    expect(shouldNudge(project, NOW)).toBe(false);
  });
});
