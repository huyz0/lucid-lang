import type { Result } from "./types.js";
import { theme } from "./theme.js";

/** Mark, colours and a short phrase for a result, as the checker words it. */
export function verdictStyle(res: Result): { mark: string; colour: string; soft: string; summary: string } {
  const steps = res.trace ? Math.max(0, res.trace.steps.length - 1) : 0;
  const n = `${steps} ${steps === 1 ? "step" : "steps"}`;
  switch (res.verdict) {
    case "holds":
      return { mark: "✓", colour: theme.pass, soft: theme.passSoft, summary: "holds" };
    case "witnessed":
      return { mark: "✓", colour: theme.pass, soft: theme.passSoft, summary: `holds; reached in ${n}` };
    case "fails": {
      let summary: string;
      if (steps === 0 && res.trace?.failure) {
        summary = `fails: ${res.trace.failure}`;
      } else if (res.trace?.loop_start !== null && res.trace?.loop_start !== undefined) {
        summary = `fails after ${n} (repeats forever)`;
      } else {
        summary = `fails after ${n}`;
      }
      return { mark: "✗", colour: theme.fail, soft: theme.failSoft, summary };
    }
    case "unknown":
      return {
        mark: "?",
        colour: theme.unknown,
        soft: theme.unknownSoft,
        summary: `could not be checked: ${res.reason ?? ""}`.trim(),
      };
  }
}
