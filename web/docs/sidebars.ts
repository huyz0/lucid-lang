import type { SidebarsConfig } from "@docusaurus/plugin-content-docs";
import { groups } from "./pages.ts";

export default {
  docs: [
    "getting-started",
    {
      type: "category" as const,
      label: "Learn the basics",
      collapsed: false,
      items: ["learn/first-file", "learn/shape", "learn/prove"],
    },
    "command-line",
    "generated/examples",
    "vscode",
    "debug",
    "ai",
    "comparison",
    ...groups.map(({ label, pages }) => ({
      type: "category" as const,
      label,
      collapsed: label === "Checking real code" || label === "Project",
      items: [
        ...pages.flatMap(({ to }) =>
          to === "patterns"
            ? ["generated/patterns", "generated/pattern-examples"]
            : ["generated/" + to],
        ),
        ...(label === "Project"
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
  ],
} satisfies SidebarsConfig;
