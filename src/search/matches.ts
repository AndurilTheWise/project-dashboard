import type { Project } from "../api/catalog";

/**
 * Lowercase, accent-free text for matching, so "bilisim" finds "bilişim".
 * Turkish dotless ı and dotted İ both fold to plain i.
 */
export function foldText(text: string): string {
  return text
    .replace(/İ/g, "i")
    .replace(/ı/g, "i")
    .toLowerCase()
    .normalize("NFD")
    .replace(/\p{Diacritic}/gu, "");
}

/** True when every word of `query` appears in the Project's name, description, or a Tag. */
export function matchesQuery(project: Project, query: string): boolean {
  const words = foldText(query).split(/\s+/).filter(Boolean);
  if (words.length === 0) return true;
  const haystack = foldText([project.name, project.description, ...project.tags].join(" "));
  return words.every((word) => haystack.includes(word));
}
