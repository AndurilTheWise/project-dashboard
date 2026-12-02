/** How long the "here it is" highlight stays on a card after Add folder. */
const FLASH_MS = 1400;

/** Scrolls to a Project's card, focuses it and briefly highlights it. Returns false if it isn't rendered. */
export function focusAddedCard(id: string): boolean {
  const card = document.querySelector<HTMLElement>(`[data-project-id="${CSS.escape(id)}"]`);
  const button = card?.querySelector<HTMLButtonElement>(".card__open");
  if (!card || !button) return false;
  card.scrollIntoView?.({ block: "nearest", inline: "nearest" });
  button.focus();
  card.classList.add("card--flash");
  window.setTimeout(() => card.classList.remove("card--flash"), FLASH_MS);
  return true;
}
