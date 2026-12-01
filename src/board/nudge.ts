import type { Project } from "../api/catalog";

/** Days without activity before an Active Project gets the "Pause?" nudge (docs/spec.md §6.1). */
export const INACTIVE_AFTER_DAYS = 90;
const DAY_MS = 86_400_000;

/**
 * True for an Active, present Project untouched for [`INACTIVE_AFTER_DAYS`].
 * "Keep active" restarts the count from the dismissal, or from later activity.
 */
export function shouldNudge(project: Project, now: Date): boolean {
  if (project.status !== "active" || project.missing || !project.lastActivity) return false;
  const lastActivity = Date.parse(project.lastActivity);
  const dismissed = project.suggestionDismissedAt ? Date.parse(project.suggestionDismissedAt) : Number.NEGATIVE_INFINITY;
  const since = Math.max(lastActivity, dismissed);
  return now.getTime() - since >= INACTIVE_AFTER_DAYS * DAY_MS;
}
