import type { ReactElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";

/**
 * A drawing as a standalone SVG file: an XML declaration and the markup.
 * Works in Node and in the browser.
 */
export function renderSvg(element: ReactElement): string {
  return `<?xml version="1.0" encoding="UTF-8"?>\n${renderToStaticMarkup(element)}\n`;
}
