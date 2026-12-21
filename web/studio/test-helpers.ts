import assert from "node:assert/strict";
import type { Locator } from "playwright-core";

export async function visibleBox(locator: Locator) {
  const bounds = await locator.boundingBox();
  assert.ok(bounds, "Expected a visible element for " + locator.toString());
  return bounds;
}

// Passed directly to Playwright's evaluate, so this runs inside the browser.
export function pathPoint(el: Element, fraction: number) {
  if (!(el instanceof SVGPathElement)) throw Error("Expected an SVG path");
  const matrix = el.getScreenCTM();
  if (!matrix) throw Error("Missing SVG screen transform");
  const { x, y } = el
    .getPointAtLength(el.getTotalLength() * fraction)
    .matrixTransform(matrix);
  return { x, y };
}
export function screenPoint(el: Element, point: { x: number; y: number }) {
  if (!(el instanceof SVGGraphicsElement))
    throw Error("Expected an SVG graphic");
  const matrix = el.getScreenCTM();
  if (!matrix) throw Error("Missing SVG screen transform");
  const p = new DOMPoint(point.x, point.y).matrixTransform(matrix);
  return [p.x, p.y] as const;
}
