/** What a card can ask the app to do. */
export interface CardHandlers {
  onOpen: (id: string) => void;
  /** Open the drawer and start the Locate flow for a Missing Project. */
  onLocate: (id: string) => void;
  onRemove: (id: string) => void;
}
