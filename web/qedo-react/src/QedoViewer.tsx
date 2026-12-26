import { useEffect, useState, type CSSProperties, type KeyboardEvent } from "react";
import type { QedoDocument } from "./types.js";
import { ModelDiagram } from "./ModelDiagram.js";
import { ResultsList } from "./ResultsList.js";
import { pickResult } from "./figure.js";
import { SequenceDiagram } from "./SequenceDiagram.js";
import { StateGraphView, tracePath } from "./StateGraphView.js";
import { StateView } from "./StateView.js";
import { TraceTimeline } from "./TraceTimeline.js";
import { show } from "./values.js";
import { SANS } from "./text.js";
import { theme } from "./theme.js";

export type ViewerTab = "model" | "state" | "timeline" | "sequence" | "graph";

export interface QedoViewerProps {
  doc: QedoDocument;
  /** The tab shown first. */
  tab?: ViewerTab;
  /** The step to show. The viewer goes there whenever this or `doc` changes. */
  step?: number;
  /** Milliseconds per step when playing. */
  playInterval?: number;
}

const TAB_NAMES: Record<ViewerTab, string> = {
  model: "Model",
  state: "State",
  timeline: "Timeline",
  sequence: "Sequence",
  graph: "State graph",
};

const button: CSSProperties = {
  font: "inherit",
  padding: "4px 10px",
  border: `1px solid ${theme.line}`,
  borderRadius: 6,
  background: theme.card,
  color: theme.ink,
  cursor: "pointer",
};

/**
 * Everything about a checked model on one page: the results, and for the
 * picked result its trace in linked views. Picking a step anywhere (a
 * timeline column, a sequence row, the slider, or the arrow keys) moves every
 * view to it.
 */
export function QedoViewer({ doc, tab: firstTab = "model", step: wanted, playInterval = 900 }: QedoViewerProps) {
  const [modelIndex, setModelIndex] = useState(0);
  const model = doc.models[modelIndex] ?? null;
  const firstResult = (i: number) => {
    const m = doc.models[i];
    const r = m ? pickResult(m) : null;
    return r === null ? null : m.check.results.indexOf(r);
  };
  const [resultIndex, setResultIndex] = useState<number | null>(() => firstResult(0));
  const [step, setStep] = useState(wanted ?? 0);
  const [tab, setTab] = useState<ViewerTab>(firstTab);
  const [playing, setPlaying] = useState(false);

  const trace = model !== null && resultIndex !== null ? model.check.results[resultIndex]?.trace ?? null : null;
  const count = trace?.steps.length ?? 0;
  const last = Math.max(0, count - 1);

  useEffect(() => {
    if (wanted !== undefined) setStep(wanted);
  }, [wanted, doc]);

  useEffect(() => {
    if (!playing) return;
    const id = setInterval(() => {
      setStep((s) => {
        if (s >= last) {
          setPlaying(false);
          return s;
        }
        return s + 1;
      });
    }, playInterval);
    return () => clearInterval(id);
  }, [playing, last, playInterval]);

  if (doc.errors && doc.errors.length > 0) {
    return (
      <div style={{ fontFamily: SANS, color: theme.ink }}>
        <h2 style={{ fontSize: 18 }}>The model has errors</h2>
        {doc.errors.map((e, i) => (
          <pre key={i} style={{ background: theme.failSoft, padding: 12, borderRadius: 6, overflowX: "auto" }}>
            {e.text}
          </pre>
        ))}
      </div>
    );
  }
  if (model === null) {
    return <div style={{ fontFamily: SANS }}>Nothing to show: the document has no models.</div>;
  }

  const pickModel = (i: number) => {
    setModelIndex(i);
    setResultIndex(firstResult(i));
    setStep(0);
    setPlaying(false);
  };
  const pickResultAt = (i: number) => {
    setResultIndex(i);
    setStep(0);
    setPlaying(false);
  };
  const go = (s: number) => setStep(Math.min(last, Math.max(0, s)));
  const onKey = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "ArrowRight") go(step + 1);
    else if (e.key === "ArrowLeft") go(step - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(last);
    else return;
    e.preventDefault();
  };
  const tabs: ViewerTab[] = ["model", "state", "timeline", "sequence", "graph"];
  const enabled = (t: ViewerTab) => (t === "graph" ? model.check.graph !== null : t === "model" || trace !== null);
  const shown = enabled(tab) ? tab : "model";
  const cur = trace?.steps[step] ?? null;
  const graphPath = trace && model.check.graph ? tracePath(model.check.graph, trace) : [];

  return (
    <div tabIndex={0} onKeyDown={onKey} style={{ fontFamily: SANS, color: theme.ink, outline: "none" }}>
      <div style={{ display: "flex", alignItems: "baseline", gap: 12, marginBottom: 12 }}>
        <h2 style={{ fontSize: 20, margin: 0 }}>{model.name || "Model"}</h2>
        {doc.models.length > 1 && (
          <label style={{ fontSize: 13, color: theme.muted }}>
            {"Constants "}
            <select value={modelIndex} onChange={(e) => pickModel(Number(e.target.value))}>
              {doc.models.map((m, i) => (
                <option key={i} value={i}>
                  {m.sweep.map((s) => `${s.name} = ${show(s.value)}`).join(", ")}
                </option>
              ))}
            </select>
          </label>
        )}
        <span style={{ fontSize: 13, color: theme.muted }}>
          {`${model.check.states.toLocaleString("en")} states${model.check.incomplete.length > 0 ? " (incomplete)" : ""}`}
        </span>
      </div>
      <div style={{ display: "flex", gap: 16, alignItems: "flex-start" }}>
        <aside style={{ width: 280, flex: "none" }}>
          <ResultsList model={model} selected={resultIndex} onSelect={pickResultAt} />
          {model.check.error && <p style={{ color: theme.fail }}>{model.check.error}</p>}
          {model.check.notes.map((n, i) => (
            <p key={i} style={{ color: theme.muted, fontSize: 12 }}>
              {n}
            </p>
          ))}
        </aside>
        <main style={{ flex: 1, minWidth: 0 }}>
          <div role="tablist" style={{ display: "flex", gap: 4, marginBottom: 8 }}>
            {tabs.map((t) => (
              <button
                key={t}
                type="button"
                role="tab"
                aria-selected={shown === t}
                disabled={!enabled(t)}
                onClick={() => setTab(t)}
                style={{
                  ...button,
                  background: shown === t ? theme.accent : theme.card,
                  color: shown === t ? "#fff" : enabled(t) ? theme.ink : theme.faint,
                  cursor: enabled(t) ? "pointer" : "default",
                }}
              >
                {TAB_NAMES[t]}
              </button>
            ))}
          </div>
          {trace !== null && (
            <div style={{ display: "flex", alignItems: "center", gap: 6, marginBottom: 8, fontSize: 13 }}>
              <button type="button" style={button} onClick={() => go(0)} aria-label="First step">
                ⏮
              </button>
              <button type="button" style={button} onClick={() => go(step - 1)} aria-label="Previous step">
                ◀
              </button>
              <button
                type="button"
                style={button}
                onClick={() => {
                  if (step >= last) setStep(0);
                  setPlaying(!playing);
                }}
                aria-label={playing ? "Pause" : "Play"}
              >
                {playing ? "⏸" : "▶"}
              </button>
              <button type="button" style={button} onClick={() => go(step + 1)} aria-label="Next step">
                ▶|
              </button>
              <button type="button" style={button} onClick={() => go(last)} aria-label="Last step">
                ⏭
              </button>
              <input
                type="range"
                min={0}
                max={last}
                value={step}
                aria-label="Step"
                onChange={(e) => go(Number(e.target.value))}
                style={{ flex: "0 1 240px" }}
              />
              <span aria-live="polite">
                {step === 0 ? "0. initial state" : `${step}. ${cur?.text ?? ""}`}
                {trace.loop_start !== null && step === last ? ` (back to step ${trace.loop_start}; repeats forever)` : ""}
              </span>
            </div>
          )}
          {step === last && trace?.waiting !== undefined && (
            <ul aria-label={trace.loop_start === null ? "What each one waits for" : "What nothing forces"} style={{ margin: "0 0 8px", paddingLeft: 20, fontSize: 13, color: theme.fail, overflowWrap: "anywhere" }}>
              {trace.waiting.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          )}
          <div style={{ overflow: "auto", border: `1px solid ${theme.line}`, borderRadius: 8 }}>
            {shown === "model" && <ModelDiagram model={model} state={cur?.state ?? null} />}
            {shown === "state" && cur !== null && (
              <StateView
                model={model}
                state={cur.state}
                prev={step > 0 ? trace!.steps[step - 1].state : null}
                caption={step === 0 ? "initial state" : `after step ${step}: ${cur.text}`}
              />
            )}
            {shown === "timeline" && trace !== null && <TraceTimeline model={model} trace={trace} selected={step} onSelect={go} />}
            {shown === "sequence" && trace !== null && <SequenceDiagram model={model} trace={trace} selected={step} onSelect={go} />}
            {shown === "graph" && model.check.graph !== null && (
              <StateGraphView model={model} graph={model.check.graph} trace={trace} selected={graphPath[step] ?? null} />
            )}
          </div>
        </main>
      </div>
    </div>
  );
}
