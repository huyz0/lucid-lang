import { atIndex, required } from "./guards.ts";
import type * as G from "./geometry.ts";
import { editLabel } from "./inline.ts";
import { attachment, pointId } from "./ports.ts";

// Restrict references to the current positions map and the exact owner.
// All endpoints, including hidden and parallel links, are stored here.
export function renameSite(positions: G.Positions, ref: string, next: string) {
  if (next === ref) return;
  const entry = positions.get("point " + ref);
  if (!entry) return;
  positions.delete("point " + ref);
  positions.set("point " + next, entry);
  for (const [key, pos] of positions) {
    if (!pos.ports?.some((p) => p.ref === ref)) continue;
    positions.set(key, {
      ...pos,
      ports: pos.ports.map((p) => (p.ref === ref ? { ref: next } : p)),
    });
  }
}

export function siteNames(
  map: SVGSVGElement,
  session: G.Session,
  commit: (positions: G.Positions, rename?: G.Rename) => void,
  preview: G.Preview,
) {
  const scroll = required(map.parentElement, "map.parentElement"),
    canvas = required(scroll.parentElement, "scroll.parentElement");
  const tip = document.createElement("div");
  tip.className = "siteNameTip";
  tip.setAttribute("role", "tooltip");
  tip.hidden = true;
  canvas.append(tip);
  let cancel: (() => void) | null;
  const nameLabel = document.createElement("b");
  tip.append(nameLabel);
  function place(el: HTMLElement, box: G.Box, site: G.Port) {
    const { x, y } = attachment(box, site);
    const p = new DOMPoint(x, y).matrixTransform(
      required(map.getScreenCTM(), "map.getScreenCTM()"),
    );
    const bounds = canvas.getBoundingClientRect(),
      area = scroll.getBoundingClientRect();
    const top = p.y - 14 - el.offsetHeight;
    const above =
      (site.side !== "bottom" && top >= area.top + 4) ||
      p.y + 14 + el.offsetHeight > area.bottom;
    el.style.left =
      Math.max(
        5,
        Math.min(
          bounds.width - el.offsetWidth - 5,
          p.x - bounds.left - el.offsetWidth / 2,
        ),
      ) + "px";
    el.style.top =
      Math.max(
        4,
        Math.min(
          bounds.height - el.offsetHeight - 4,
          (above ? top : p.y + 14) - bounds.top,
        ),
      ) + "px";
  }
  function hide() {
    if (cancel) return;
    tip.hidden = true;
  }
  function dismiss() {
    hide();
    cancel?.();
  }
  scroll.addEventListener("pointerdown", dismiss, true);
  scroll.addEventListener("scroll", hide);
  required(
    canvas.querySelector<HTMLElement>("#pointMode"),
    "#pointMode",
  ).addEventListener("click", dismiss);
  map.addEventListener("pointerleave", hide);
  // Hit test in graph space: a connected endpoint handle may cover a
  // diamond outside editing mode and must still respond to dragging.
  map.addEventListener("pointermove", (event) => {
    if (event.buttons || cancel) {
      hide();
      return;
    }
    const m = required(map.getScreenCTM(), "map.getScreenCTM()");
    const p = new DOMPoint(event.clientX, event.clientY).matrixTransform(
      m.inverse(),
    );
    for (const box of session.drawing.siteBoxes.values()) {
      for (const site of box.sites ?? []) {
        const q = attachment(box, site);
        if (Math.hypot(p.x - q.x, p.y - q.y) * m.a > 8) continue;
        if (!tip.hidden && tip.dataset.ref === site.ref) return;
        tip.dataset.ref = site.ref;
        nameLabel.textContent = atIndex(
          required(site.ref, "site.ref").split("."),
          1,
        );
        tip.hidden = false;
        place(tip, box, site);
        return;
      }
    }
    hide();
  });
  return function namePoint(
    positions: G.Positions,
    ref: string,
    adding: boolean,
  ) {
    dismiss();
    const [owner, name] = ref.split(".");
    if (!owner || !name) return;
    const site = required(
      required(positions.get("point " + ref), 'positions.get("point " + ref)')
        .site,
      'positions.get("point " + ref).site',
    );
    const box = session.drawing.siteBoxes.get(owner);
    if (!box) return;
    tip.hidden = false;
    tip.dataset.ref = ref;
    nameLabel.textContent = name;
    place(tip, box, site);
    function close() {
      cancel = null;
      hide();
    }
    cancel = () => {
      nameLabel.blur();
    };
    editLabel(
      nameLabel,
      name,
      "Connection point name",
      (value) => {
        const next = owner + "." + value;
        if (!pointId.test(next))
          return "Use a letter or underscore first, then letters, digits or underscores.";
        if (next !== ref && positions.has("point " + next))
          return "Already used on " + owner;
        return "";
      },
      (value) => {
        close();
        const next = owner + "." + value;
        if (!adding && next === ref) return;
        renameSite(positions, ref, next);
        commit(positions, adding ? undefined : { ref, next });
      },
      () => {
        close();
        if (adding) preview(session.positions);
      },
    );
    nameLabel.oninput = () => {
      place(tip, box, site);
    };
  };
}
