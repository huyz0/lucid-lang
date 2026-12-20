# Lucid on the web

TypeScript packages that draw what the Lucid checker finds. They read
**Lucid View JSON**, the document `lucid check --json model.lucid` writes
(format: [`lucid-react/src/types.ts`](lucid-react/src/types.ts)).

| Package | What it is |
| --- | --- |
| [`lucid-react`](lucid-react) (`@lucid-lang/react`) | React components that draw a model, a state or a trace as SVG |
| [`lucid-render`](lucid-render) (`@lucid-lang/render`) | the `lucid-render` command: any view as an SVG or PNG file |
| [`demo`](demo) | a page with the interactive viewer over the test models (`npm run dev -w demo`) |

```sh
npm ci
npm run build       # all three packages
npm run coverage    # tests with the coverage gates (95% of lines)
npm run typecheck
```

## Views

| Component | Shows |
| --- | --- |
| `ModelDiagram` | the shared variables and top-level actions, a card per actor (variables, process steps as a graph, actions and handlers), channels with arrows from senders and to receivers, and the results. Given a state, each process step shows which copies are at it. |
| `StateView` | one state: variables (enum chips, `view` bars and colours, collections as cells, maps as tables), a card per actor copy with its current step, channel queues. Values that changed since the previous state are highlighted. |
| `TraceTimeline` | a trace as a table: a column per step, a row per variable, changed cells highlighted, "repeats forever" arrow for lasso traces |
| `SequenceDiagram` | a lane per actor copy, a row per step, message arrows from send to receive; lost messages end in a cross, undelivered ones trail off; shaded lanes where a copy is part-way through its process |
| `StateGraphView` | the whole reachable graph of small models (at most 64 states), laid out with dagre, with a trace's path highlighted |
| `LucidViewer` | all of the above, linked: pick a result, then step through its trace with the buttons, the slider, the arrow keys, or by clicking a timeline column or sequence row |

Every view is a standalone `<svg>` sized from the data alone (text is measured
with built-in font metrics), so the same component renders in the browser, on
a server, and to files:

```tsx
import { renderSvg, SequenceDiagram } from "@lucid-lang/react";

const doc = JSON.parse(output_of_lucid_check_json);
const model = doc.models[0];
const svg = renderSvg(<SequenceDiagram model={model} trace={model.check.results[0].trace} />);
```

## lucid-render

```text
lucid-render model.lucid -o model.png                       # the model diagram
lucid-render model.lucid --view sequence -o bug.svg         # the first failure's trace
lucid-render model.lucid --view state --step 3 -o s3.png
lucid-render model.json --property "mutual exclusion" --view timeline
lucid-render model.lucid --all --format png --out-dir images/
```

A `.lucid` file is checked with the `lucid` command (`--lucid <path>` or
`$LUCID` to choose it); a `.json` file is used as is. PNGs are rasterised with
resvg at 2× by default (`--scale`); text uses Liberation Sans and Liberation
Mono when installed (`--font file.ttf` adds others).

## Tests

- `lucid-react/test/render.test.tsx` draws every fixture in every view and
  checks each SVG is well formed; 14 fixtures have saved drawings in
  `test/snapshots` (`npx vitest -u` rewrites them; look at the diff).
- The fixtures are written by the checker's own test
  (`crates/lucid-checker/tests/suite/json.rs`), so they always match what the
  checker produces.
- `npm run mutants -w lucid-react` and `-w lucid-render` run Stryker.
