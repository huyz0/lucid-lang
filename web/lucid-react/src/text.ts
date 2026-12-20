/**
 * Text measurement without a browser, so layouts are the same in the browser,
 * in server rendering and in exported images. Values and names use a
 * monospace font (every character is 0.6 em wide in the common ones); headings
 * use Helvetica-like widths.
 */

// Liberation Sans and Mono come first: they have Arial's and Courier's widths
// and are what image export finds on Linux (resvg takes the first family it
// knows). Arial and Helvetica have the same widths.
export const SANS = "'Liberation Sans', Arial, Helvetica, sans-serif";
export const MONO = "'Liberation Mono', 'DejaVu Sans Mono', Menlo, Consolas, monospace";

/** Helvetica advance widths for ASCII 32..126, in 1/1000 em. */
const HELVETICA = [
  278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556,
  556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667,
  611, 778, 722, 278, 500, 667, 556, 833, 722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667,
  667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500,
  222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584,
];

export type FontKind = "sans" | "mono";

export interface Font {
  kind: FontKind;
  size: number;
  bold?: boolean;
}

/** Width of `text` in pixels. */
export function measure(text: string, font: Font): number {
  if (font.kind === "mono") {
    return [...text].length * 0.6 * font.size;
  }
  let units = 0;
  for (const ch of text) {
    const code = ch.codePointAt(0)!;
    units += code >= 32 && code <= 126 ? HELVETICA[code - 32] : 600;
  }
  // A little room for fonts slightly wider than Helvetica.
  return (units / 1000) * font.size * 1.04 * (font.bold ? 1.08 : 1);
}

/** `text` cut to fit `width`, ending with an ellipsis when cut. */
export function truncate(text: string, font: Font, width: number): string {
  if (measure(text, font) <= width) {
    return text;
  }
  const chars = [...text];
  while (chars.length > 0 && measure(chars.join("") + "…", font) > width) {
    chars.pop();
  }
  return chars.join("") + "…";
}

/** Splits `text` into lines no wider than `width`, breaking at spaces. */
export function wrap(text: string, font: Font, width: number): string[] {
  const lines: string[] = [];
  let line = "";
  for (const word of text.split(/\s+/).filter((w) => w !== "")) {
    const next = line === "" ? word : `${line} ${word}`;
    if (line !== "" && measure(next, font) > width) {
      lines.push(line);
      line = word;
    } else {
      line = next;
    }
  }
  if (line !== "") {
    lines.push(line);
  }
  return lines.map((l) => truncate(l, font, width));
}
