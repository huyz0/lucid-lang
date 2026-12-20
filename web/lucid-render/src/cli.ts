/**
 * lucid-render: draw a Lucid model, state or trace as SVG or PNG.
 *
 *   lucid-render model.lucid -o model.png
 *   lucid-render model.lucid --view sequence --property "mutual exclusion" -o trace.svg
 *   lucid-render model.json --all --out-dir images/
 */
import { mkdir, writeFile } from "node:fs/promises";
import { basename, extname, join } from "node:path";
import { parseArgs } from "node:util";
import { FigureError, loadDocument, RenderError, toPng, toSvg, VIEWS, type ViewName } from "./index.js";

export const USAGE = `usage: lucid-render <model.lucid | doc.json> [options]

Draws a checked Lucid model. A .lucid file is checked with \`lucid check --json\`;
a .json file is that command's output.

options:
  --view <name>       model (default), state, timeline, sequence or graph
  --property <name>   the result whose trace to draw (default: the first failure)
  --step <n>          trace step for the state and model views (default: the last)
  --model <n>         which model of a constant sweep (default: 0)
  -o, --out <file>    write to this .svg or .png file (default: SVG on stdout)
  --all               draw every view that applies
  --out-dir <dir>     where --all writes (default: .)
  --format <svg|png>  file type for --all (default: svg)
  --scale <n>         PNG pixels per SVG unit (default: 2)
  --font <file>       a .ttf/.otf font for PNG text (repeatable)
  --lucid <path>      the lucid command (default: $LUCID, else lucid)
  -h, --help          show this help`;

export interface Io {
  stdout: (s: string) => void;
  stderr: (s: string) => void;
}

const defaultIo: Io = {
  stdout: (s) => process.stdout.write(s),
  stderr: (s) => process.stderr.write(s),
};

function int(name: string, v: string | undefined): number | undefined {
  if (v === undefined) return undefined;
  const n = Number(v);
  if (!Number.isInteger(n) || n < 0) throw new RenderError(`--${name} takes a whole number, not "${v}"`);
  return n;
}

/** Runs the command; returns the exit status (0 ok, 1 cannot draw, 2 usage). */
export async function main(argv: string[], io: Io = defaultIo): Promise<number> {
  let args;
  try {
    args = parseArgs({
      args: argv,
      allowPositionals: true,
      options: {
        view: { type: "string" },
        property: { type: "string" },
        step: { type: "string" },
        model: { type: "string" },
        out: { type: "string", short: "o" },
        all: { type: "boolean" },
        "out-dir": { type: "string" },
        format: { type: "string" },
        scale: { type: "string" },
        // Stryker disable next-line BooleanLiteral: resvg takes one font path or several.
        font: { type: "string", multiple: true },
        lucid: { type: "string" },
        help: { type: "boolean", short: "h" },
      },
    });
  } catch (e) {
    io.stderr(`${(e as Error).message}\n\n${USAGE}\n`);
    return 2;
  }
  const { values: o, positionals } = args;
  if (o.help) {
    io.stdout(`${USAGE}\n`);
    return 0;
  }
  if (positionals.length !== 1) {
    io.stderr(`${USAGE}\n`);
    return 2;
  }
  const input = positionals[0];
  const view = (o.view ?? "model") as ViewName;
  if (!VIEWS.includes(view)) {
    io.stderr(`unknown view "${o.view}"; use one of ${VIEWS.join(", ")}\n`);
    return 2;
  }
  const format = o.format ?? "svg";
  if (format !== "svg" && format !== "png") {
    io.stderr(`--format is svg or png, not "${format}"\n`);
    return 2;
  }
  try {
    const step = int("step", o.step);
    const model = int("model", o.model);
    const scale = o.scale === undefined ? undefined : Number(o.scale);
    const png = (svg: string) => toPng(svg, { scale, fonts: o.font });
    const doc = await loadDocument(input, { lucid: o.lucid });
    if (o.all) {
      const dir = o["out-dir"] ?? process.cwd();
      await mkdir(dir, { recursive: true });
      const stem = basename(input, extname(input));
      let wrote = 0;
      for (const v of VIEWS) {
        let svg: string;
        try {
          svg = toSvg(doc, { view: v, property: o.property, step, model });
        } catch (e) {
          if (e instanceof FigureError) {
            io.stderr(`skipped ${v}: ${e.message}\n`);
            continue;
          }
          throw e;
        }
        const file = join(dir, `${stem}-${v}.${format}`);
        await writeFile(file, format === "png" ? png(svg) : svg);
        io.stdout(`${file}\n`);
        wrote++;
      }
      return wrote > 0 ? 0 : 1;
    }
    const svg = toSvg(doc, { view, property: o.property, step, model });
    if (o.out === undefined) {
      io.stdout(svg);
    } else if (extname(o.out).toLowerCase() === ".png") {
      await writeFile(o.out, png(svg));
    } else {
      await writeFile(o.out, svg);
    }
    return 0;
  } catch (e) {
    if (e instanceof FigureError || e instanceof RenderError) {
      io.stderr(`lucid-render: ${e.message}\n`);
      return 1;
    }
    throw e;
  }
}
