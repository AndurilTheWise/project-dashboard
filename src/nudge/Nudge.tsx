import "./nudge.css";
import { INACTIVE_AFTER_DAYS } from "../board/nudge";

interface NudgeProps {
  onPause: () => void;
  onKeepActive: () => void;
  size?: "sm" | "md";
}

/** A gentle suggestion; the owner decides (docs/spec.md §6.1). */
export function Nudge({ onPause, onKeepActive, size = "sm" }: NudgeProps) {
  return (
    <div className={`nudge nudge--${size}`}>
      <span className="nudge__text">No activity in {INACTIVE_AFTER_DAYS}+ days. Pause?</span>
      <button type="button" className="nudge__link" onClick={onPause}>
        Pause
      </button>
      <button type="button" className="nudge__link nudge__link--dim" onClick={onKeepActive}>
        Keep active
      </button>
    </div>
  );
}
