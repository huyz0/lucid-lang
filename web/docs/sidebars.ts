import type { SidebarsConfig } from "@docusaurus/plugin-content-docs";
import { menu } from "./pages.ts";

export default {
  docs: menu.map(({ label, items }) => ({
    type: "category" as const,
    label,
    collapsed: label === "Reference" || label === "More",
    items: [
      ...items.map((item) =>
        typeof item === "string"
          ? item
          : { type: "category" as const, label: item.label, collapsed: false, items: item.items },
      ),
      ...(label === "More"
        ? [
            {
              type: "link" as const,
              label: "Full specification",
              href: "https://github.com/huyz0/qedo/blob/main/design/qedo-spec-v0.md",
            },
          ]
        : []),
    ],
  })),
} satisfies SidebarsConfig;
