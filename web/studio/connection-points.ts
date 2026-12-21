import { required } from "./guards.ts";
import type * as G from "./geometry.ts";
import { renameKey } from "./shortcuts.ts";
import { siteNames } from "./point-names.ts";
import { attachment, choosePort } from "./ports.ts";
import { external } from "./position-rules.ts";

// A group keeps its point IDs when switching between a frame and a bundle.
export function indexSites(drawing: G.Drawing, positions: G.Positions) {
  const boxes = new Map<string, G.Box>();
  for (const box of [...drawing.clusters, ...drawing.nodes]) {
    if (box.key.startsWith("page:")) continue;
    box.ownerId = external(box.key);
    box.sites = [];
    boxes.set(box.ownerId, box);
  }
  for (const [key, pos] of positions) {
    if (!pos.site) continue;
    const ref = key.slice(6);
    boxes.get(ref.split(".")[0] ?? "")?.sites?.push({ ...pos.site, ref });
  }
  drawing.siteBoxes = boxes;
}

export function paintSites(layer: SVGElement, drawing: G.Drawing) {
  const borders = [],
    dots = [];
  for (const box of drawing.siteBoxes.values()) {
    const { x, y, width, height, ownerId } = box;
    if (!ownerId) continue;
    borders.push(
      '<rect class="siteBorder" data-owner="' +
        ownerId +
        '" x="' +
        (x - width / 2) +
        '" y="' +
        (y - height / 2) +
        '" width="' +
        width +
        '" height="' +
        height +
        '" rx="' +
        (box.members ? 14 : 11) +
        '"><title>Click to add a connection point</title></rect>',
    );
    for (const site of box.sites ?? []) {
      if (!site.ref || !site.side || site.percent == null) continue;
      const p = attachment(box, site);
      const title = site.ref + " · " + site.side + " " + site.percent + "%";
      dots.push(
        '<g data-owner="' +
          ownerId +
          '" data-site="' +
          site.ref +
          '" transform="translate(' +
          p.x +
          " " +
          p.y +
          ')" aria-label="' +
          title +
          '"><circle r="8" fill="transparent"/><path d="M0 -5 L5 0 0 5 -5 0 Z"/></g>',
      );
    }
  }
  layer.innerHTML = borders.join("") + dots.join("");
  if (layer.closest<SVGElement>(".editingPoints"))
    for (const el of layer.querySelectorAll<SVGElement>("[data-site]"))
      el.setAttribute("tabindex", "0");
}

function removeSite(positions: G.Positions, ref: string) {
  positions.delete("point " + ref);
  // Reset every consumer, including links hidden by collapsed groups.
  for (const [key, pos] of positions) {
    if (!pos.ports?.some((p) => p.ref === ref)) continue;
    const ports = pos.ports.map((p) => (p.ref === ref ? { auto: true } : p));
    if (ports.every((p) => p.auto)) positions.delete(key);
    else positions.set(key, { ...pos, ports });
  }
}

export function mountSites(
  map: SVGSVGElement,
  session: G.Session,
  finish: G.Finish,
  preview: G.Preview,
) {
  const layer = document.createElementNS("http://www.w3.org/2000/svg", "g");
  layer.classList.add("siteLayer");
  map.append(layer);
  paintSites(layer, session.drawing);
  const ghost = document.createElementNS("http://www.w3.org/2000/svg", "g");
  ghost.classList.add("pointGhost");
  ghost.innerHTML = '<path d="M0 -5 L5 0 0 5 -5 0 Z"/>';
  layer.after(ghost);
  layer.addEventListener("pointermove", (event) => {
    if (!(event.target instanceof Element)) return;

    const el = event.target.closest<SVGElement>(".siteBorder");
    ghost.classList.toggle("visible", !!el && !event.buttons);
    if (!el || event.buttons) return;
    const box = session.drawing.siteBoxes.get(
      required(el.dataset.owner, "el.dataset.owner"),
    );
    if (!box?.ownerId) return;
    const p = new DOMPoint(event.clientX, event.clientY).matrixTransform(
      required(map.getScreenCTM(), "map.getScreenCTM()").inverse(),
    );
    const pos = attachment(
      box,
      choosePort([required(box, "box")], p, 1, false).port,
    );
    ghost.setAttribute("transform", "translate(" + pos.x + " " + pos.y + ")");
  });
  layer.addEventListener("pointerleave", () => {
    ghost.classList.remove("visible");
  });
  function commit(
    positions: G.Positions,
    rename?: { ref: string; next: string },
  ) {
    session.positions = positions;
    const m = required(map.getScreenCTM(), "map.getScreenCTM()");
    finish(m.a, m, true, rename);
  }
  const namePoint = siteNames(map, session, commit, preview);
  function remove(el: SVGElement) {
    const positions = new Map(session.positions);
    removeSite(positions, required(el.dataset.site, "el.dataset.site"));
    commit(positions);
  }
  layer.addEventListener("dblclick", (e) => {
    if (!(e.target instanceof Element)) return;

    const el = e.target.closest<SVGElement>("[data-site]");
    if (!el) return;
    e.preventDefault();
    e.stopPropagation();
    namePoint(
      new Map(session.positions),
      required(el.dataset.site, "el.dataset.site"),
      false,
    );
  });
  layer.addEventListener("keydown", (e) => {
    if (!(e.target instanceof Element)) return;

    const el = e.target.closest<SVGElement>("[data-site]");
    if (el && (renameKey(e) || e.key === "Enter")) {
      e.preventDefault();
      namePoint(
        new Map(session.positions),
        required(el.dataset.site, "el.dataset.site"),
        false,
      );
    }
    if (el && ["Delete", "Backspace"].includes(e.key)) {
      e.preventDefault();
      remove(el);
    }
  });
  layer.addEventListener("pointerdown", (e) => {
    if (!(e.target instanceof Element)) return;

    const el = e.target.closest<SVGElement>("[data-owner]");
    if (!el || e.button !== 0 || !e.isPrimary) return;
    const siteElement = el;
    e.stopPropagation();
    el.focus({ preventScroll: true });
    const box = session.drawing.siteBoxes.get(
      required(el.dataset.owner, "el.dataset.owner"),
    );
    if (!box?.ownerId) return;
    ghost.classList.remove("visible");
    let n = 1;
    const reserved = new Set<string>();
    for (const entry of session.positions.values())
      for (const p of entry.ports ?? []) if (p.ref) reserved.add(p.ref);
    while (
      session.positions.has("point " + box.ownerId + ".p" + n) ||
      reserved.has(box.ownerId + ".p" + n)
    )
      n++;
    const ref = el.dataset.site ?? box.ownerId + ".p" + n;
    const positions = new Map(session.positions);
    const inverse = required(
      map.getScreenCTM(),
      "map.getScreenCTM()",
    ).inverse();
    let moved = false,
      frame: number | null;
    function setSite(event: PointerEvent) {
      const p = new DOMPoint(event.clientX, event.clientY).matrixTransform(
        inverse,
      );
      const { side, percent } = choosePort(
        [required(box, "box")],
        p,
        1,
        false,
      ).port;
      if (side && percent != null)
        positions.set("point " + ref, { parents: [], site: { side, percent } });
    }
    function move(event: PointerEvent) {
      if (event.pointerId !== e.pointerId) return;
      if (!moved) {
        if (
          Math.hypot(event.clientX - e.clientX, event.clientY - e.clientY) < 3
        )
          return;
        moved = true;
        layer.setPointerCapture(e.pointerId);
      }
      setSite(event);
      if (!frame)
        frame = requestAnimationFrame(() => {
          frame = null;
          preview(positions);
        });
    }
    function end(event: PointerEvent) {
      if (event.pointerId !== e.pointerId) return;
      if (frame != null) cancelAnimationFrame(frame);
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      if (!map.isConnected) return;
      if (event.type === "pointercancel") {
        if (moved) preview(session.positions);
        return;
      }
      if (!moved && siteElement.dataset.site) return;
      setSite(event);
      if (!siteElement.dataset.site) {
        preview(positions);
        namePoint(positions, ref, true);
      } else commit(positions);
    }
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  });
}
