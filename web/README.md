# Qedo on the web

TypeScript packages that draw what the Qedo checker finds. They read
**Qedo View JSON**, the document `qedo check --json model.qed` writes
(format: [`qedo-react/src/types.ts`](qedo-react/src/types.ts)).

| Package | What it is |
| --- | --- |
| [`qedo-react`](qedo-react) (`@qedo/react`) | React components that draw a model, a state or a trace as SVG |
| [`qedo-render`](qedo-render) (`@qedo/render`) | the `qedo-render` command: any view as an SVG or PNG file |
| [`vscode`](vscode) | the extension for VS Code: checking, debugging, coverage and diagrams |
| [`docs`](docs) | the documentation site, which also publishes [Studio](studio) |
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
| `QedoViewer` | all of the above, linked: pick a result, then step through its trace with the buttons, the slider, the arrow keys, or by clicking a timeline column or sequence row |

Every view is a standalone `<svg>` sized from the data alone (text is measured
with built-in font metrics), so the same component renders in the browser, on
a server, and to files:

```tsx
import { renderSvg, SequenceDiagram } from "@qedo/react";

const doc = JSON.parse(output_of_qedo_check_json);
const model = doc.models[0];
const svg = renderSvg(<SequenceDiagram model={model} trace={model.check.results[0].trace} />);
```

## qedo-render

```text
qedo-render model.qed -o model.png                       # the model diagram
qedo-render model.qed --view sequence -o bug.svg         # the first failure's trace
qedo-render model.qed --view state --step 3 -o s3.png
qedo-render model.json --property "mutual exclusion" --view timeline
qedo-render model.qed --all --format png --out-dir images/
```

A `.qed` file is checked with the `qedo` command (`--qedo <path>` or
`$QEDO` to choose it); a `.json` file is used as is. PNGs are rasterised with
resvg at 2× by default (`--scale`); text uses Liberation Sans and Liberation
Mono when installed (`--font file.ttf` adds others).

## Tests

- `qedo-react/test/render.test.tsx` draws every fixture in every view and
  checks each SVG is well formed; 14 fixtures have saved drawings in
  `test/snapshots` (`npx vitest -u` rewrites them; look at the diff).
- The fixtures are written by the checker's own test
  (`crates/qedo-checker/tests/suite/json.rs`), so they always match what the
  checker produces.
- `npm run mutants -w qedo-react` and `-w qedo-render` run Stryker.
