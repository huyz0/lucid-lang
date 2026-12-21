import { atIndex, required } from "./guards.ts";
import type * as T from "./types.ts";
export interface Snapshot {
  open?: string[];
  page?: number;
  range?: Interval;
  history?: Interval[];
  kind?: string;
  unit?: number;
}
import type { Projection, ProjectionQuery, Interval } from "./worker.ts";
// The full graph stays in the checker worker. Keep only one overview and
// one page of outgoing transitions for the selected state on the UI thread.
let serial = 0;
export function explorer(
  model: T.Model,
  worker: Worker,
  refresh: (changed: boolean) => void,
  jump: (id: number) => void,
  esc: T.Escape,
  group: string,
) {
  const total = model.check.states,
    index = required(model.check.explorer, "model.check.explorer").index;
  const levels = Object.values(
    model.view.find(
      (h) => h.widget[0] === "group" && "@" + atIndex(h.targets, 0) === group,
    )?.options ?? {},
  );
  const nested = levels.length > 1;
  let opened: string[] = [],
    page = 0,
    focus: string | undefined,
    treeOpen = false,
    scroll = 0;
  const cacheKey = () =>
    JSON.stringify([
      cuts(),
      unit,
      kind,
      range,
      history.length > 0,
      opened,
      page,
    ]);
  let history: Interval[] = [],
    range: Interval = [0, total],
    kind = "all",
    unit: number | undefined,
    offset = 0;
  let revealId: number | undefined,
    graph: T.Graph,
    detail: NonNullable<Projection["detail"]>,
    graphKey: string | null,
    detailKey: string | null,
    pending: { query: number; key: string; gKey: string; dKey: string } | null,
    lastSelected: number;
  const cuts = () => {
    const [start, end] = range;
    const width = Math.ceil((end - start) / 8);
    const ids = [0];
    for (let id = start; id < end; id += width) if (id) ids.push(id);
    ids.push(end);
    if (end < total) ids.push(total);
    return ids;
  };
  function ensure(selected: number, inspect: boolean) {
    if (lastSelected !== selected) {
      offset = 0;
      lastSelected = selected;
    }
    const limits = cuts(),
      gKey = cacheKey(),
      dKey = [selected, unit, offset, inspect].join("/");
    const needGraph = !inspect && (graphKey !== gKey || revealId != null);
    // Symmetry-reduced traces may contain a concrete state with no stored ID.
    const needDetail = selected >= 0 && detailKey !== dKey;
    if (!needGraph && !needDetail) {
      pending = null;
      return true;
    }
    const key = gKey + "|" + dKey;
    if (pending?.key === key) return false;
    pending = { query: ++serial, key, gKey, dKey };
    worker.postMessage({
      query: serial,
      tree: nested
        ? {
            open: opened,
            page,
            ...(focus != null ? { focus } : {}),
            depth: levels.length,
          }
        : null,
      ...(revealId != null ? { reveal: revealId } : {}),
      group,
      range,
      expanded: history.length > 0,
      index,
      selected: needDetail ? selected : -1,
      inspect,
      ...(unit != null ? { unit } : {}),
      kind,
      offset,
      cuts: needGraph ? limits : null,
    } satisfies ProjectionQuery);
    return false;
  }
  function receive(data: Projection) {
    if (data.query !== pending?.query) return;
    if (data.graph?.tree) {
      opened = data.graph.tree.open;
      page = data.graph.tree.page;
      focus = undefined;
      revealId = undefined;
      pending.gKey = cacheKey();
    }
    if (data.path) {
      range = data.path.range;
      history = data.path.history;
      revealId = undefined;
      pending.gKey = JSON.stringify([
        cuts(),
        unit,
        kind,
        range,
        history.length > 0,
      ]);
    }
    if (data.graph) {
      graph = data.graph;
      graphKey = pending.gKey;
    }
    if (data.detail) {
      detail = data.detail;
      detailKey = pending.dKey;
    }
    pending = null;
    refresh(false);
  }
  function expand(start: number, end: number) {
    if (start < range[0] || end > range[1]) history = [[0, total]];
    else history.push(range);
    range = [start, end];
    refresh(true);
  }
  function reset() {
    opened = [];
    page = 0;
    treeOpen = false;
    focus = undefined;
    revealId = undefined;
    history = [];
    range = [0, total];
    unit = undefined;
    kind = "all";
    offset = 0;
  }
  function reveal(id: number) {
    if (nested) {
      kind = "all";
      unit = undefined;
      offset = 0;
      treeOpen = false;
      revealId = id;
      jump(id);
      return;
    }
    reset();
    if (group) {
      revealId = id;
      jump(id);
      return;
    }
    while (range[1] - range[0] > 8) {
      const [lo, hi] = range,
        step = Math.ceil((hi - lo) / 8);
      const start = lo + Math.floor((id - lo) / step) * step;
      history.push(range);
      range = [start, Math.min(start + step, hi)];
    }
    jump(id);
  }
  function toolbar(canvas: HTMLElement) {
    const bar = document.createElement("div");
    bar.className = "exploreBar";
    const [start, end] = range;
    const shown = graph.states.reduce((n, s) => n + (s.count ?? 1), 0);
    const text = graph.focus
      ? esc(graph.focus)
      : history.length
        ? "S" + start + "–" + (end - 1)
        : "Overview";
    bar.innerHTML = `<div class="graphFilters">
      <select aria-label="Filter states"><option value="all">All states</option><option value="initial">Initial</option><option value="branch">Branching</option><option value="terminal">Terminal</option></select>
      <select aria-label="Filter transitions"><option value="">All transitions</option></select>
      <form><input type="search" placeholder="Go to S…" aria-label="Go to state" title="Enter a state ID from S0 to S${total - 1}" required><button title="Go to state">→</button></form></div>
      <div class="groupPath"><button data-up title="Collapse current group" ${history.length ? "" : "disabled"}>↑ Collapse</button>
      <b>${text}</b><small>${shown === total ? total.toLocaleString() : shown.toLocaleString() + " / " + total.toLocaleString()} states</small>
      <button data-reset>Reset view</button></div>`;
    const [states, actions] = bar.querySelectorAll("select");
    if (!states || !actions) return;
    states.value = kind;
    states.onchange = () => {
      kind = states.value;
      refresh(true);
    };
    model.units.forEach((u, i) => {
      actions.add(new Option(u.name, String(i)));
    });
    actions.value = String(unit ?? "");
    actions.onchange = () => {
      unit = actions.value === "" ? undefined : +actions.value;
      offset = 0;
      refresh(true);
    };
    required(
      bar.querySelector<HTMLButtonElement>("[data-up]"),
      "[data-up]",
    ).onclick = () => {
      range = history.pop() ?? [0, total];
      refresh(true);
    };
    required(
      bar.querySelector<HTMLButtonElement>("[data-reset]"),
      "[data-reset]",
    ).onclick = () => {
      reset();
      refresh(true);
    };
    const form = required(bar.querySelector("form"), "form"),
      input = required(form.querySelector("input"), "input");
    input.oninput = () => {
      input.setCustomValidity("");
    };
    form.onsubmit = (e) => {
      e.preventDefault();
      const id = Number(input.value.trim().replace(/^s/i, ""));
      if (!/^s?\d+$/i.test(input.value.trim()) || id >= total) {
        input.setCustomValidity("Enter S0 through S" + (total - 1));
        input.reportValidity();
        return;
      }
      reveal(id);
    };
    if (nested) branches(bar);
    canvas.prepend(bar);
    for (const header of canvas.querySelectorAll<SVGElement>(
      "[data-collapse]",
    )) {
      header.onclick = () => {
        treeOpen = false;
        toggle(required(header.dataset.collapse, "header.dataset.collapse"));
      };
      header.onkeydown = (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          header.dispatchEvent(new MouseEvent("click"));
        }
      };
    }
    if (nested && graph.tree?.focus) {
      const header = canvas.querySelector(
        '[data-collapse="' + graph.tree.focus + '"]',
      );
      const first = Number(graph.tree.focus.split(":")[1]);
      const node = graph.states.findIndex((n) => n.start === first);
      (header ?? canvas.querySelector(`[data-index="${node}"]`))?.classList.add(
        "rangeFocus",
      );
    }
    if (history.length) {
      const nodes = [...canvas.querySelectorAll<SVGElement>(".node")];
      const focus = nodes.filter((el) => {
        const node =
          graph.states[+required(el.dataset.index, "el.dataset.index")];
        return (
          node?.start != null &&
          node.end != null &&
          node.start >= start &&
          node.end <= end
        );
      });
      if (!focus.some((el) => el.classList.contains("selected")))
        focus[0]?.classList.add("rangeFocus");
      for (const el of nodes)
        if (!focus.includes(el)) el.classList.add("contextGroup");
    }
    canvas.querySelectorAll<SVGElement>("[data-group]").forEach((el) => {
      const s = graph.states[+required(el.dataset.group, "el.dataset.group")];

      el.onclick = () => {
        if (!s) return;
        if (!nested) {
          if (s.start != null && s.end != null) expand(s.start, s.end);
          return;
        }
        treeOpen = false;
        if (s.page != null) {
          page = s.page;
          refresh(true);
        } else if (s.key) toggle(s.key);
      };
      el.onkeydown = (e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          el.dispatchEvent(new MouseEvent("click"));
        }
      };
    });
    if (!shown) {
      const empty = document.createElement("div");
      empty.className = "graphEmpty";
      empty.innerHTML =
        "<b>No matching states</b><small>Change the filters or reset the view.</small>";
      canvas.append(empty);
    }
  }
  function toggle(key: string) {
    // Keep nested choices in memory when the parent is folded.
    if (opened.includes(key)) opened = opened.filter((k) => k !== key);
    else opened = [...opened, key];
    focus = key;
    refresh(true);
  }
  function branches(bar: HTMLElement) {
    const { rows, pages } = required(graph.tree, "graph.tree");
    const path = required(
      bar.querySelector<HTMLElement>(".groupPath"),
      ".groupPath",
    );
    const last = opened.findLast((key) => rows.some((row) => row.key === key));
    const up = required(
      path.querySelector<HTMLButtonElement>("[data-up]"),
      "[data-up]",
    );
    up.disabled = !last;
    up.onclick = () => {
      if (last) toggle(last);
    };
    required(path.querySelector("b"), "b").remove();
    const trigger = document.createElement("button");
    trigger.className = "treeToggle";
    trigger.textContent = "Branches ▾";
    trigger.setAttribute("aria-expanded", String(treeOpen));
    path.prepend(trigger);
    const panel = document.createElement("div");
    panel.className = "branchList";
    panel.hidden = !treeOpen;
    trigger.onclick = () => {
      treeOpen = !treeOpen;
      panel.hidden = !treeOpen;
      trigger.setAttribute("aria-expanded", String(treeOpen));
      if (treeOpen) panel.scrollTop = scroll;
    };
    const heading = document.createElement("div");
    heading.className = "branchHeader";
    const title = document.createElement("b");
    title.textContent = levels.join(" › ");
    title.title = title.textContent;
    const close = document.createElement("button");
    close.textContent = "Done";
    close.onclick = trigger.onclick;
    heading.append(title, close);
    panel.append(heading);
    const levelBar = document.createElement("div");
    levelBar.className = "levelToggles";
    for (const [i, name] of levels.entries()) {
      const items = rows.filter((n) => n.level === i);
      const closeAll = items.length && items.every((n) => n.open);
      const label = (closeAll ? "Collapse" : "Expand") + " level " + (i + 1);
      const button = document.createElement("button");
      button.disabled = !items.length;
      button.setAttribute("aria-label", label);
      button.textContent = (closeAll ? "− " : "+ ") + "Level " + (i + 1);
      button.title = label + " · " + name;
      button.onclick = () => {
        const changed = new Set(opened);
        for (const item of items)
          if (closeAll) changed.delete(item.key);
          else changed.add(item.key);
        opened = [...changed];
        focus = atIndex(items, 0).key;
        scroll = 0;
        refresh(true);
      };
      levelBar.append(button);
    }
    panel.append(levelBar);
    bar.onkeydown = (e) => {
      if (e.key === "Escape" && treeOpen) {
        trigger.click();
        trigger.focus();
      }
    };
    for (const row of rows) {
      const b = document.createElement("button");
      b.className = "branch";
      b.style.paddingLeft = 10 + row.depth * 15 + "px";
      b.setAttribute("aria-expanded", String(row.open));
      const full = row.path.join(" › ");
      b.setAttribute("aria-label", (row.open ? "Collapse " : "Expand ") + full);
      b.title = full + " · " + (levels[row.level] ?? "States");
      b.innerHTML =
        "<span>" +
        (row.open ? "▾" : "▸") +
        "</span><span>" +
        esc(row.title) +
        "</span><small>" +
        (row.end - row.start).toLocaleString() +
        "</small>";
      b.onclick = () => {
        scroll = panel.scrollTop;
        toggle(row.key);
      };
      panel.append(b);
    }
    if (pages > 1) {
      const nav = document.createElement("span");
      nav.className = "groupPages";
      for (const delta of [-1, 1]) {
        const button = document.createElement("button");
        button.textContent = delta < 0 ? "‹" : "›";
        button.disabled = page + delta < 0 || page + delta >= pages;
        button.onclick = () => {
          page += delta;
          refresh(true);
        };
        if (delta > 0) nav.append(page + 1 + "/" + pages);
        nav.append(button);
      }
      required(path.querySelector("small"), "small").replaceWith(nav);
    }
    bar.append(panel);
    if (treeOpen)
      requestAnimationFrame(() => {
        panel.scrollTop = scroll;
      });
  }
  function pager(article: HTMLElement, selected: number) {
    const nav = document.createElement("div");
    nav.className = "statePage";
    nav.innerHTML = `<b>S${selected}</b><small>${detail.total.toLocaleString()} outgoing${unit == null ? "" : " · " + esc(atIndex(model.units, unit).name)}</small>`;
    if (detail.total > 50) {
      for (const direction of [-1, 1]) {
        const b = document.createElement("button");
        b.textContent = direction < 0 ? "Previous" : "More";
        b.disabled = direction < 0 ? !offset : offset + 50 >= detail.total;
        b.onclick = () => {
          offset += 50 * direction;
          refresh(true);
        };
        nav.append(b);
      }
    }
    article.prepend(nav);
  }
  return {
    ensure,
    receive,
    toolbar,
    pager,
    reset,
    snapshot: () => ({
      open: opened,
      page,
      history,
      range,
      kind,
      ...(unit == null ? {} : { unit }),
    }),
    restore(saved: Snapshot) {
      if (nested) {
        opened = saved.open?.slice() ?? [];
        page = saved.page ?? 0;
      }
      if (saved.range && !nested) {
        range = saved.range;
        history = saved.history?.slice() ?? [];
        kind = saved.kind ?? "all";
        unit = saved.unit;
      }
    },
    get graph() {
      return graph;
    },
    get detail() {
      return detail;
    },
  };
}
