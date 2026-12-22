/**
 * Draws Qedo models, states and traces to SVG and PNG files.
 *
 * The drawings come from `@qedo/react` rendered on the server; PNGs
 * are rasterised from the SVG with resvg, so both look the same.
 */
import { execFile } from "node:child_process";
import { readFile } from "node:fs/promises";
import { extname } from "node:path";
import { Resvg } from "@resvg/resvg-js";
import { figure, renderSvg, type FigureOptions, type QedoDocument } from "@qedo/react";

export { FigureError, VIEWS, type ViewName, type FigureOptions } from "@qedo/react";

/** A problem with the input or the tools, worded for the command line. */
export class RenderError extends Error {}

export interface LoadOptions {
  /** The `qedo` command (default: `$QEDO`, else `qedo` on the PATH). */
  qedo?: string;
}

/**
 * Reads a Qedo View JSON file, or checks a `.qed` model with
 * `qedo check --json` and reads its output.
 */
export async function loadDocument(path: string, opts: LoadOptions = {}): Promise<QedoDocument> {
  if (extname(path) === ".json") {
    // Stryker disable next-line StringLiteral: JSON.parse reads a Buffer the same way.
    const text = await readFile(path, "utf8").catch((e: NodeJS.ErrnoException) => {
      throw new RenderError(`cannot read ${path}: ${e.code ?? e.message}`);
    });
    return parse(text, path);
  }
  const qedo = opts.qedo ?? process.env.QEDO ?? "qedo";
  const out = await new Promise<string>((resolve, reject) => {
    execFile(qedo, ["check", "--json", path], { maxBuffer: 256 * 1024 * 1024 }, (err, stdout, stderr) => {
      // 1 means some property fails, 2 a model error and 3 a check cut short
      // by a limit; all still print JSON.
      // A process killed by a signal has no exit code.
      const code = err ? err.code : 0;
      if (code === 0 || ((code === 1 || code === 2 || code === 3) && stdout.trim() !== "")) {
        resolve(stdout);
      } else if (code === "ENOENT") {
        reject(new RenderError(`cannot run "${qedo}": install the Qedo checker or pass --qedo <path>`));
      } else {
        reject(new RenderError(`${qedo} check --json ${path} failed: ${(stderr || String(err)).trim()}`));
      }
    });
  });
  return parse(out, path);
}

function parse(text: string, path: string): QedoDocument {
  let doc: QedoDocument;
  try {
    doc = JSON.parse(text) as QedoDocument;
  } catch (e) {
    throw new RenderError(`${path} is not Qedo View JSON: ${(e as Error).message}`);
  }
  if (doc?.version !== 1 || !Array.isArray(doc.models)) {
    throw new RenderError(`${path} is not Qedo View JSON version 1`);
  }
  return doc;
}

/** One drawing as SVG text. */
export function toSvg(doc: QedoDocument, opts: FigureOptions): string {
  return renderSvg(figure(doc, opts));
}

export interface PngOptions {
  /** Pixels per SVG unit (default 2, for sharp images on high-density screens). */
  scale?: number;
  /** Extra font files (.ttf or .otf) to draw text with. */
  fonts?: string[];
}

/** Rasterises an SVG drawing. */
export function toPng(svg: string, opts: PngOptions = {}): Buffer {
  const scale = opts.scale ?? 2;
  if (!(scale > 0 && scale <= 16)) {
    throw new RenderError(`scale must be between 0 and 16, not ${scale}`);
  }
  // Stryker disable all: which fonts draw the text is checked by eye on the
  // images CI uploads, not by tests.
  const resvg = new Resvg(svg, {
    fitTo: { mode: "zoom", value: scale },
    font: {
      loadSystemFonts: true,
      fontFiles: opts.fonts ?? [],
      defaultFontFamily: "Liberation Sans",
      sansSerifFamily: "Liberation Sans",
      monospaceFamily: "Liberation Mono",
    },
  });
  // Stryker restore all
  return resvg.render().asPng();
}
