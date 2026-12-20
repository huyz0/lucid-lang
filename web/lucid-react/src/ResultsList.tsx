import type { Model } from "./types.js";
import { resultLabel } from "./rows.js";
import { SANS } from "./text.js";
import { theme } from "./theme.js";
import { verdictStyle } from "./verdict.js";

export interface ResultsListProps {
  model: Model;
  /** Index into `model.check.results`. */
  selected?: number | null;
  /** Called with a result's index when a result with a trace is picked. */
  onSelect?: (index: number) => void;
}

/** The check results as a list; results with a trace can be picked. */
export function ResultsList({ model, selected = null, onSelect }: ResultsListProps) {
  return (
    <ul style={{ listStyle: "none", margin: 0, padding: 0, fontFamily: SANS, fontSize: 13 }}>
      {model.check.results.map((res, i) => {
        const v = verdictStyle(res);
        const pickable = res.trace !== null && res.trace.steps.length > 0 && onSelect !== undefined;
        const isSel = selected === i;
        return (
          <li key={i} style={{ margin: "2px 0" }}>
            <button
              type="button"
              disabled={!pickable}
              aria-pressed={isSel}
              onClick={pickable ? () => onSelect(i) : undefined}
              style={{
                display: "flex",
                gap: 8,
                width: "100%",
                textAlign: "left",
                padding: "6px 8px",
                border: `1px solid ${isSel ? theme.accent : "transparent"}`,
                borderRadius: 6,
                background: isSel ? theme.accentSoft : "transparent",
                cursor: pickable ? "pointer" : "default",
                font: "inherit",
                color: theme.ink,
              }}
            >
              <span style={{ color: v.colour, fontWeight: 700, width: 12 }} aria-hidden>
                {v.mark}
              </span>
              <span>
                <span style={{ display: "block" }}>{resultLabel(res.name, res.binding)}</span>
                <span style={{ display: "block", color: theme.muted, fontSize: 12 }}>{v.summary}</span>
              </span>
            </button>
          </li>
        );
      })}
    </ul>
  );
}
