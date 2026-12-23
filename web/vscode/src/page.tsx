// What runs inside the page with the diagrams.
import { flushSync } from "react-dom";
import { createRoot } from "react-dom/client";
import { QedoViewer } from "../../qedo-react/src/QedoViewer.tsx";
import type { Drawn, Shown } from "./diagrams.ts";

declare function acquireVsCodeApi(): { postMessage(message: unknown): void };

const element = document.getElementById("root");
if (element) {
  const root = createRoot(element);
  const code = acquireVsCodeApi();
  let count = 0;
  window.addEventListener("message", ({ data }: MessageEvent<Shown>) => {
    // A run that is debugged keeps the tab that the person picked.
    document.body.className = data.step === undefined ? "" : "run";
    const key = data.step === undefined ? ++count : "run";
    flushSync(() => {
      root.render(
        <QedoViewer
          key={key}
          doc={data.document}
          step={data.step}
          tab={data.step === undefined ? "model" : "state"}
        />,
      );
    });
    const pictures = element.querySelectorAll("svg").length;
    code.postMessage({ step: data.step, pictures } satisfies Drawn);
  });
  code.postMessage("ready");
}
