import "./drawer.css";
import type { KeyboardEvent, ReactNode, Ref } from "react";

const FOCUSABLE =
  'button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [href], [tabindex]:not([tabindex="-1"])';

/** Keeps Tab and Shift+Tab cycling inside the drawer. */
function trapTab(e: KeyboardEvent<HTMLElement>): void {
  const focusable = Array.from(e.currentTarget.querySelectorAll<HTMLElement>(FOCUSABLE));
  if (focusable.length === 0) return;
  const first = focusable[0];
  const last = focusable[focusable.length - 1];
  if (e.shiftKey && document.activeElement === first) {
    e.preventDefault();
    last.focus();
  } else if (!e.shiftKey && document.activeElement === last) {
    e.preventDefault();
    first.focus();
  }
}

interface DrawerShellProps {
  /** id of the element naming the dialog. */
  labelledBy: string;
  /** Label for the dimmed backdrop, which closes the drawer on click. */
  backdropLabel: string;
  className?: string;
  onClose: () => void;
  children: ReactNode;
}

/** A right-hand modal drawer over a dimmed board: Escape or a backdrop click closes it, Tab stays inside. */
export function DrawerShell({ labelledBy, backdropLabel, className, onClose, children }: DrawerShellProps) {
  return (
    <div className="drawer-layer">
      <button type="button" className="drawer__backdrop" aria-label={backdropLabel} onClick={onClose} />
      <aside
        className={className ? `drawer ${className}` : "drawer"}
        role="dialog"
        aria-modal="true"
        aria-labelledby={labelledBy}
        onKeyDown={(e) => {
          if (e.key === "Escape") {
            e.stopPropagation();
            onClose();
          } else if (e.key === "Tab") {
            trapTab(e);
          }
        }}
      >
        {children}
      </aside>
    </div>
  );
}

interface CloseButtonProps {
  onClose: () => void;
  buttonRef?: Ref<HTMLButtonElement>;
}

export function DrawerCloseButton({ onClose, buttonRef }: CloseButtonProps) {
  return (
    <button ref={buttonRef} type="button" className="icon-btn" aria-label="Close" onClick={onClose}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true">
        <path d="M6 6l12 12M18 6 6 18" />
      </svg>
    </button>
  );
}
