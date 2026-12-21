import { atIndex, required } from "./guards.ts";
import type * as T from "./types.ts";
import { keys } from "./shortcuts.ts";
import { prepare } from "./appearance.ts";
import { layer } from "./layers.ts";
import { lessons } from "./lessons.ts";
import { createSample } from "./editor.ts";
import { parse } from "./machine.ts";
import { systemModel } from "./system-model.ts";
import { processTree } from "./flow-model.ts";
import { draw, value, highlightTransitions } from "./graph.ts";

export function installLibrary({
  $,
  esc,
  icon,
  modal,
  dialog,
  load,
  createWorker,
}: Omit<T.UI, "getEditor" | "toast"> & {
  load: (lesson: (typeof lessons)[number]) => void;
  createWorker: () => Worker;
}) {
  $("examples").onclick = () => {
    modal(
      "Example library",
      `<div id="library"><div id="topics">${lessons.map((l, i) => `<button type="button" data-lesson="${i}"><small>${esc(l.topic)}</small><b>${esc(l.title)}</b></button>`).join("")}</div>
   <section><div id="lessonIntro"></div>
   <div class="lessonSplit"><div class="lessonPanel"><div class="lessonBar">${icon("FileCode2")}<b id="sampleName"></b><div class="space"></div><button type="button" id="copyExample"></button></div><div id="sample"></div></div>
   <div class="lessonPanel"><div class="lessonBar">${icon("Workflow")}<button type="button" id="showModel">Model</button><button type="button" id="showGraph" hidden>State graph</button></div>
   <div id="lessonModel"></div><div id="lessonGraph" hidden></div><div id="lessonStats"></div></div></div>
   <div class="lessonActions"><small>Click a model step to find it in the source.</small><button id="openExample" type="button" class="primary">Open a copy ${icon("ChevronRight")}</button></div></section></div>`,
    );
    const sample = createSample($("sample"));
    let worker: Worker | undefined;
    dialog.addEventListener(
      "close",
      () => {
        sample.destroy();
        worker?.terminate();
      },
      { once: true },
    );
    function preview(index: number) {
      const l = atIndex(lessons, index);
      $("topics")
        .querySelectorAll("button")
        .forEach((b, i) => {
          b.setAttribute("aria-pressed", String(i === index));
          b.onclick = () => {
            preview(i);
          };
        });
      $("lessonIntro").innerHTML =
        "<b>" + esc(l.title) + "</b><p>" + esc(l.description) + "</p>";
      $("sampleName").textContent = l.name + ".lucid";
      sample.set(l.source);
      const doc = parse(l.source),
        model = systemModel(doc);
      const button = (line: number, title: string, type = "statement") =>
        `<button type="button" data-at="${line}" class="lessonStep ${type}"><span>${esc(title)}</span><small>${line + 1}</small></button>`;
      function group(
        nodes: import("./flow-model.ts").FlowNode[],
        depth = 0,
      ): string {
        return nodes
          .map(
            (n) =>
              button(n.line, n.text ?? "", n.kind) +
              (n.children.length
                ? `<div class="lessonBranch" data-layer="${layer(depth + 1)}">` +
                  group(n.children, depth + 1) +
                  "</div>"
                : "") +
              group(n.branches, depth),
          )
          .join("");
      }
      const cards = model.actors.map((a) => {
        const tree = a.process ? processTree(doc, a) : null;
        return `<div class="lessonActor"><div>${icon("Box")}<b>${esc(a.name)}</b><small>${esc(a.params.replace(/^count /, "× ") || "× 1")}</small></div>${a.items.map((i) => (i === a.process ? '<div class="lessonProcess">' + icon("Workflow") + " Process</div>" + group(required(tree, "tree").root.children) : button(i.line, i.head, i.kind))).join("")}</div>`;
      });
      const channels = model.channels.map((c) =>
        button(c.line, atIndex(doc.clean, c.line), "channel"),
      );
      const globals = doc.top
        .filter((i) => /^(var|const|def) /.test(atIndex(doc.clean, i)))
        .map((i) => button(i, atIndex(doc.clean, i), "var"));
      const container = $("lessonModel");
      container.innerHTML =
        (globals.length
          ? '<div class="lessonActor"><div>' +
            icon("Layers") +
            "<b>Shared state</b></div>" +
            globals.join("") +
            "</div>"
          : "") + [cards[0], ...channels, ...cards.slice(1)].join("");
      container.scrollTop = 0;
      container.onclick = (e) => {
        if (!(e.target instanceof Element)) return;

        const target = e.target.closest<HTMLElement>("[data-at]");
        if (!target) return;
        container
          .querySelector<HTMLElement>("[aria-current]")
          ?.removeAttribute("aria-current");
        target.setAttribute("aria-current", "true");
        sample.jump(+required(target.dataset.at, "target.dataset.at"));
      };
      function showGraph(on: boolean) {
        $("lessonGraph").hidden = !on;
        container.hidden = on;
        $("showModel").setAttribute("aria-pressed", String(!on));
        $("showGraph").setAttribute("aria-pressed", String(on));
      }
      showGraph(false);
      $("showGraph").hidden = true;
      $("showModel").onclick = () => {
        showGraph(false);
      };
      $("lessonGraph").replaceChildren();
      $("lessonStats").textContent = "Checking model…";
      worker?.terminate();
      const active = (worker = createWorker());
      active.onmessage = ({ data }: MessageEvent<T.CheckResult>) => {
        if (worker !== active || !dialog.open) return;
        active.terminate();
        const previewModel = data.models[0],
          c = previewModel?.check;
        if (!previewModel || !c) {
          $("lessonStats").textContent = "Preview unavailable";
          return;
        }
        const m = previewModel;
        $("lessonStats").innerHTML =
          '<span class="' +
          (c.all_hold ? "ok" : "bad") +
          '">' +
          (c.all_hold
            ? "All passed"
            : c.incomplete.length
              ? "Incomplete"
              : "Counterexample") +
          "</span> · " +
          c.states +
          " states · " +
          c.steps +
          " transitions";
        prepare(m, l.source);
        const g = c.graph;
        if (!g?.states.length) return;
        $("showGraph").hidden = false;
        $("showGraph").onclick = () => {
          showGraph(true);
        };
        function graph(i: number) {
          const state = atIndex(required(g, "g").states, i);
          const info = Object.entries(state.globals ?? {})
            .map(([k, v]) => k + " = " + value(v))
            .concat(
              (state.actors ?? []).map(
                (a) => a.copy + " · " + (a.done ? "done" : a.at || "active"),
              ),
            );
          $("lessonGraph").innerHTML =
            draw(m, i, esc)
              .replace('id="arrow"', 'id="lessonArrow"')
              .replaceAll("url(#arrow)", "url(#lessonArrow)") +
            "<small>" +
            esc(info.join(" · ")) +
            "</small>";
          highlightTransitions($("lessonGraph"));
          $("lessonGraph")
            .querySelectorAll<HTMLElement>("[data-state]")
            .forEach((node) => {
              node.onclick = () => {
                graph(+required(node.dataset.state, "node.dataset.state"));
              };
              node.onkeydown = (e) => {
                if (e.key === "Enter" || e.key === " ")
                  node.dispatchEvent(new MouseEvent("click"));
              };
            });
        }
        graph(g.init[0] ?? 0);
      };
      active.postMessage(l.source);
      const copy = $("copyExample");
      copy.onclick = async () => {
        try {
          await navigator.clipboard.writeText(l.source);
          copy.innerHTML = icon("CircleCheck") + "Copied";
        } catch {
          sample.select();
          copy.textContent = keys("Press Ctrl C");
        }
      };
      copy.innerHTML = icon("Copy") + " Copy code";
      $("openExample").onclick = () => {
        dialog.close();
        load(l);
      };
    }
    preview(0);
  };
}
