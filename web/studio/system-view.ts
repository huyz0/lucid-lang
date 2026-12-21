import { atIndex, hasKey, required } from "./guards.ts";
import type * as T from "./types.ts";
export function drawSystem(
  model: T.SystemModel,
  layout: T.Board,
  connecting: string | null,
  {
    icon,
    esc,
    colors,
  }: {
    icon: T.Icon;
    esc: T.Escape;
    colors: ReturnType<typeof import("./appearance.ts").styles>;
  },
) {
  const paths = [],
    labels = [];
  const symbol = {
    var: "Variable",
    def: "CodeXml",
    action: "Zap",
    on: "ArrowRightLeft",
    process: "Workflow",
  };
  for (const [i, e] of model.edges.entries()) {
    const a = required(layout.points.get(e.from), "layout.points.get(e.from)"),
      b = required(layout.points.get(e.to), "layout.points.get(e.to)");
    const group = model.edges.filter(
      (x) => x.actor === e.actor && x.channel === e.channel,
    );
    const offset = (group.indexOf(e) - (group.length - 1) / 2) * 43;
    const dir = b.x > a.x ? 1 : -1;
    const startRadius =
        required(model.node(e.from), "model.node(e.from)").width / 2,
      endRadius = required(model.node(e.to), "model.node(e.to)").width / 2;
    let start = a.x + dir * startRadius,
      end = b.x - dir * (endRadius + 10);
    let x = (start + end) / 2;
    const y = (a.y + b.y) / 2 + offset;
    if (Math.abs(b.x - a.x) < startRadius + endRadius + 14) {
      start = a.x + startRadius;
      end = b.x + endRadius + 10;
      x = Math.max(start, end) + 78 + offset;
    }
    const d = `M${start} ${a.y} C${(x + start) / 2} ${a.y} ${(x + start) / 2} ${y} ${x} ${y} S${(end + x) / 2} ${b.y} ${end} ${b.y}`;
    paths.push(
      `<path class="link" d="${d}" marker-end="url(#tip)"/><path data-edge="${i}" class="hit" d="${d}"/>`,
    );
    labels.push(
      `<button class="edgeLabel messageLabel" data-edge="${i}" title="${esc(e.from + " → " + e.to + " · " + e.message)}" style="left:${x}px;top:${y}px"><span>${esc(e.name)}</span></button>`,
    );
  }
  const cards = model.nodes
    .map((n) => {
      const { x, y } = required(
        layout.points.get(n.name),
        "layout.points.get(n.name)",
      );
      const actor = n.kind === "actor";
      const badge = actor
        ? n.params.replace(/^count /, "× ") || "× 1"
        : "max " + n.capacity;
      const details = actor
        ? n.items
            .map((item, i) => {
              const title =
                item.kind === "process"
                  ? item.label || (item.loop ? "Looping process" : "Process")
                  : item.head
                      .replace(/^(var|action|def|on) /, "")
                      .replace(/:$/, "");
              const key = n.name + "." + atIndex(title.split(/[ :]/), 0);
              const tone =
                item.kind === "action"
                  ? colors.edge(key)
                  : item.kind === "var"
                    ? colors.field(
                        key,
                        required(
                          title.split("=").at(-1),
                          'title.split("=").at(-1)',
                        ).trim(),
                      )
                    : "";
              const name = title.match(/^\w+/)?.[0];
              const caption =
                ["var", "action", "process", "def"].includes(item.kind) && name
                  ? '<span><span data-rename="' +
                    item.line +
                    '">' +
                    esc(item.kind === "process" ? title : name) +
                    "</span>" +
                    esc(
                      item.kind === "process" ? "" : title.slice(name.length),
                    ) +
                    "</span>"
                  : "<span>" + esc(title) + "</span>";
              const row = `<button style="color:${tone || "inherit"}" class="member ${item.kind}" data-member="${i}" title="${esc(item.head)}">${icon(hasKey(symbol, item.kind) ? symbol[item.kind] : "CodeXml")}${caption}</button>`;
              return (
                row +
                (item.steps || [])
                  .map(
                    (step, k) =>
                      `<button class="procStep" data-sort="${String(k > 0 && !!item.simple)}" data-step="${k}" title="${esc(step.preview)}"><small>${k + 1}</small><span><span ${k ? 'data-rename="' + step.line + '"' : ""}>${esc(step.label)}</span><em>${esc(step.preview)}</em></span></button>`,
                  )
                  .join("")
              );
            })
            .join("") +
          `<button class="addMember" data-add="true">${icon("Plus")}Add behavior</button>`
        : `<button class="messageType" data-type="true">${icon("Layers")}<span>${esc(n.type)}</span></button><small>${esc([n.per ? "per " + n.per : "", ...n.options].filter(Boolean).join(" · ") || "FIFO delivery")}</small>`;
      return `<div data-key="${esc(n.name)}" class="stateCard systemCard ${n.kind} ${connecting === n.name ? "armed" : ""}" style="left:${x}px;top:${y}px;height:${n.height}px;width:${n.width}px">
   <button class="sysHeader" title="Edit ${n.kind}">${icon(actor ? "Box" : "ArrowRightLeft")}<span data-rename="${n.line}">${esc(n.name)}</span><small>${esc(badge)}</small></button>
   ${details}<button class="port left" title="Connect from ${esc(n.name)}"></button><button class="port right" title="Connect from ${esc(n.name)}"></button></div>`;
    })
    .join("");
  return (
    `<svg id="links"><defs><marker id="tip" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" markerHeight="6" orient="auto"><path d="M0 0L10 5L0 10Z"/></marker></defs>${paths.join("")}<path id="wire"/></svg>` +
    labels.join("") +
    cards
  );
}
