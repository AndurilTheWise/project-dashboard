import type { ProjectPatch } from "../api/catalog";

/** What a card can ask the app to do. */
export interface CardHandlers {
  onOpen: (id: string) => void;
  /** Open the drawer and start the Locate flow for a Missing Project. */
  onLocate: (id: string) => void;
  onRemove: (id: string) => void;
  /** Owner edits from the card itself (the nudge's Pause / Keep active). */
  onPatch: (id: string, patch: ProjectPatch) => void;
}
