import { atIndex, required } from "./guards.ts";
interface Config {
  key: string;
  pane: HTMLElement;
  vertical?: boolean;
  min: number;
  max: number;
  sign?: number;
}
// Sizes are session preferences. CSS clamps them again when the viewport changes.
export function installSplitters() {
  const main = required(document.querySelector("main"), "main"),
    side = required(document.querySelector("aside"), "aside");
  const source = required(
      document.querySelector<HTMLElement>("#source"),
      "#source",
    ),
    preview = required(
      document.querySelector<HTMLElement>("#preview"),
      "#preview",
    );
  const stacked = matchMedia("(max-width:730px)");
  function handle(
    parent: Element,
    id: string,
    label: string,
    settings: () => Config,
  ) {
    const bar = document.createElement("div");
    bar.id = id;
    bar.tabIndex = 0;
    bar.className = "splitter";
    bar.setAttribute("role", "separator");
    bar.setAttribute("aria-label", label);
    bar.title = label + " · Drag to resize, double-click to reset";
    parent.append(bar);
    function sync() {
      if (!bar.getClientRects().length) return;
      const { vertical, pane, min, max } = settings();
      bar.setAttribute(
        "aria-orientation",
        vertical ? "vertical" : "horizontal",
      );
      bar.setAttribute("aria-valuemin", String(Math.round(min)));
      bar.setAttribute("aria-valuemax", String(Math.round(max)));
      bar.setAttribute(
        "aria-valuenow",
        String(vertical ? pane.offsetWidth : pane.offsetHeight),
      );
    }
    function size(config: Config, value: number) {
      const { key, min, max } = config;
      if (key === "--editor-width") main.classList.add("sizedEditor");
      main.style.setProperty(
        key,
        Math.round(Math.max(min, Math.min(max, value))) + "px",
      );
    }
    function reset() {
      const { key } = settings();
      main.style.removeProperty(key);
      if (key === "--editor-width") main.classList.remove("sizedEditor");
    }
    bar.ondblclick = reset;
    bar.onkeydown = (e) => {
      if (e.key === "Enter") {
        reset();
        return;
      }
      const config = settings(),
        { pane, vertical, sign = 1 } = config;
      const keys = vertical
        ? ["ArrowLeft", "ArrowRight"]
        : ["ArrowUp", "ArrowDown"];
      if (!keys.includes(e.key)) return;
      e.preventDefault();
      size(
        config,
        (vertical ? pane.offsetWidth : pane.offsetHeight) +
          sign * (e.key === atIndex(keys, 0) ? -1 : 1) * (e.shiftKey ? 48 : 12),
      );
    };
    bar.onpointerdown = (e) => {
      if (e.button !== 0) return;
      e.preventDefault();
      const config = settings(),
        { pane, vertical, sign = 1 } = config;
      const position = (ev: PointerEvent) =>
        vertical ? ev.clientX : ev.clientY;
      const start = position(e),
        initial = vertical ? pane.offsetWidth : pane.offsetHeight;
      bar.setPointerCapture(e.pointerId);
      bar.classList.add("dragging");
      bar.onpointermove = (ev) => {
        size(config, initial + sign * (position(ev) - start));
      };
      bar.onlostpointercapture = () => {
        bar.classList.remove("dragging");
        bar.onpointermove = null;
      };
    };
    const observer = new ResizeObserver(sync);
    for (const el of [main, bar, settings().pane]) observer.observe(el);
  }
  handle(side, "sideSplit", "Sidebar width", () => ({
    key: "--sidebar-size",
    pane: side,
    vertical: true,
    min: 190,
    max: Math.min(520, main.clientWidth - 730),
  }));
  handle(source, "sourceSplit", "Editor size", () =>
    stacked.matches
      ? { key: "--editor-height", pane: source, min: 200, max: innerHeight }
      : {
          key: "--editor-width",
          pane: source,
          vertical: true,
          min: 270,
          max:
            main.clientWidth -
            (main.clientWidth > 950 ? side.offsetWidth + 410 : 350),
        },
  );
  const validation = required(
    document.querySelector<HTMLElement>("#validation"),
    "#validation",
  );
  handle(validation, "validationSplit", "Validation height", () => ({
    key: "--validation-size",
    pane: validation,
    sign: -1,
    min: 100,
    max: Math.max(100, preview.clientHeight - 240),
  }));
  handle(
    required(
      document.querySelector<HTMLElement>("#outlineTitle"),
      "#outlineTitle",
    ),
    "filesSplit",
    "Specifications height",
    () => ({
      key: "--files-size",
      pane: required(document.querySelector<HTMLElement>("#files"), "#files"),
      min: 54,
      max: Math.max(54, side.clientHeight - 340),
    }),
  );
}
