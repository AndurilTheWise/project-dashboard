const DAY_MS = 86_400_000;
const DAYS_PER_MONTH = 30;
const DAYS_PER_YEAR = 365;

/** "today", "2 days ago", "7 months ago", "2.3 years ago". Empty string for a bad timestamp. */
export function relativeTime(iso: string, now: Date): string {
  const then = Date.parse(iso);
  if (Number.isNaN(then)) return "";
  const days = Math.floor(Math.max(0, now.getTime() - then) / DAY_MS);

  if (days === 0) return "today";
  if (days === 1) return "yesterday";
  if (days < DAYS_PER_MONTH) return `${days} days ago`;
  if (days < DAYS_PER_YEAR) {
    const months = Math.max(1, Math.round(days / DAYS_PER_MONTH));
    return months === 1 ? "1 month ago" : `${months} months ago`;
  }
  const years = Math.round((days / DAYS_PER_YEAR) * 10) / 10;
  return years === 1 ? "1 year ago" : `${years} years ago`;
}
