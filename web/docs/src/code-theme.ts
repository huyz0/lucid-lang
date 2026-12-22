// Greys with a few muted colours, in step with Studio. No green.
import type { PrismTheme } from "prism-react-renderer";

const theme = (
  plain: PrismTheme["plain"],
  c: { comment: string; keyword: string; logic: string; name: string; string: string },
): PrismTheme => ({
  plain,
  styles: [
    { types: ["comment", "prolog", "doctype"], style: { color: c.comment, fontStyle: "italic" } },
    { types: ["keyword", "tag", "selector", "atrule"], style: { color: c.keyword } },
    {
      types: ["logic", "boolean", "number", "constant", "annotation", "important"],
      style: { color: c.logic },
    },
    { types: ["class-name", "function", "attr-name", "property"], style: { color: c.name } },
    { types: ["string", "char", "attr-value", "url", "inserted"], style: { color: c.string } },
  ],
});
export const light = theme(
  { color: "#242422", backgroundColor: "#f7f7f5" },
  { comment: "#6b6b65", keyword: "#345d79", logic: "#875921", name: "#5a5278", string: "#8a4338" },
);
export const dark = theme(
  { color: "#ededea", backgroundColor: "#202020" },
  { comment: "#9a9a95", keyword: "#a3c2d9", logic: "#dcbd92", name: "#c2b8dc", string: "#dba99d" },
);
