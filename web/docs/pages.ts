// The Markdown files of the repository that the site shows. prepare.ts copies
// them, so each text has one home and the site cannot drift from it.
export interface Page {
  /** Path in the repository. */
  from: string;
  /** Path on the site, without extension. Links from elsewhere use it, so keep it. */
  to: string;
  label: string;
  title?: string;
  /** Level 2 sections that matter only to people who work on Qedo. */
  omit?: string[];
  /** Not in the menu: only links lead to it. */
  hidden?: true;
}
/** A page with some level 2 sections of a file. Each section is on one page. */
export interface Part {
  to: string;
  label: string;
  sections: string[];
}
export interface Example {
  from: string;
  title: string;
  about: string;
}

/** The language reference of the agent skill is one file. The site has a page for
 * each topic, and docs/language.md introduces them. That page has the anchors of
 * all sections, because links to /language#actions and others exist elsewhere. */
export const language = {
  from: "skills/qedo/references/language.md",
  /** The section that only docs/language.md covers. */
  introduced: "Files",
  /** Sections that a page written for the site explains at more length, and the
   * place there. The agent skill keeps its short tables. */
  replaced: {
    "Types and values": "language/types.md#types-and-values",
    "Variables, constants, initial states":
      "language/variables.md#variables-constants-initial-states",
    "Operators, tightest first": "language/expressions.md#operators-tightest-first",
    "Built-ins": "language/functions.md#overview",
    Helpers: "language/expressions.md#helpers",
    Actions: "language/actions.md#actions",
    "Statements (in an action, handler or process step)":
      "language/actions.md#statements-in-an-action-handler-or-process-step",
    Actors: "language/actors.md#actors",
    Processes: "language/actors.md#processes",
    Modules: "language/modules.md#modules",
    "Reserved words": "language/modules.md#reserved-words",
    "Not supported yet": "language/modules.md#not-supported-yet",
  } as Record<string, string>,
  parts: [
    { to: "language/tour", label: "A model with everything", sections: ["Example"] },
  ] satisfies Part[] as Part[],
};

/** Other references of the agent skill that a page written for the site explains at
 * more length. That page has an anchor for each section of the reference. */
export const written: Record<string, { page: string; label: string }> = {
  "skills/qedo/references/properties.md": { page: "properties", label: "Rules" },
};

export const pages: Page[] = [
  {
    from: "skills/qedo/references/messaging.md",
    to: "messaging",
    label: "Messages, faults and time",
    title: "Messages, faults and time",
  },
  {
    from: "skills/qedo/references/checking.md",
    to: "checking",
    label: "Checking models",
    title: "Checking models",
  },
  {
    from: "skills/qedo/references/views.md",
    to: "views",
    label: "Views and colours",
    title: "Views and colours",
  },
  {
    from: "web/studio/README.md",
    to: "studio-guide",
    label: "Studio",
    title: "Studio guide",
    omit: ["Publish on GitHub Pages", "Build from a fresh checkout"],
  },
  { from: "design/modules.md", to: "modules", label: "Modules" },
  { from: "design/library.md", to: "library", label: "Library" },
  { from: "design/induction.md", to: "induction", label: "Proofs for every size" },
  { from: "design/refinement.md", to: "refinement", label: "Refinement" },
  { from: "design/patterns.md", to: "patterns", label: "Patterns" },
  { from: "design/tla-export.md", to: "tla-export", label: "Export to TLA+" },
  {
    from: "skills/qedo/references/conformance.md",
    to: "real-code",
    label: "Checking real code",
    title: "Checking real code",
  },
  { from: "crates/qedo-trace/README.md", to: "rust", label: "Rust", title: "Qedo for Rust" },
  { from: "libs/go/README.md", to: "go", label: "Go" },
  { from: "libs/jvm/README.md", to: "jvm", label: "Java and Kotlin" },
  {
    from: "web/qedo-trace/README.md",
    to: "typescript",
    label: "TypeScript",
    title: "Qedo for TypeScript",
  },
  {
    from: "design/attached-models.md",
    to: "attached-models",
    label: "Mapping file",
    omit: ["Release plan", "Delivery tasks"],
  },
  {
    from: "design/native-annotations.md",
    to: "native-annotations",
    label: "Annotations",
    omit: ["Delivery plan"],
  },
  { from: "design/bindings.md", to: "bindings", label: "Bindings" },
  {
    from: "design/implementation-bindings.md",
    to: "implementation-bindings",
    label: "Bindings in depth",
    hidden: true,
  },
  { from: "design/flow-format.md", to: "flow-format", label: "Code proofs and new languages" },
  { from: "CHANGELOG.md", to: "changes", label: "Changes" },
  { from: "CONTRIBUTING.md", to: "contributing", label: "Contributing" },
];

const skill = "skills/qedo/examples/";
const pattern = "examples/patterns/";
export const examples: { to: string; title: string; intro: string; models: Example[] }[] = [
  {
    to: "examples",
    title: "Examples",
    intro:
      "Complete models to read, run and copy from. Open one in Studio to change it and see what happens.",
    models: [
      {
        from: "examples/crossing.qed",
        title: "Road crossing",
        about: "A first model with a bug: cars and people can move at the same time.",
      },
      {
        from: skill + "lost_update_bug.qed",
        title: "Lost update",
        about:
          "Fails on purpose. Two transfers overwrite each other, and the comments explain how to read the run that shows it.",
      },
      {
        from: "examples/bank.qed",
        title: "Bank",
        about: "The same transfer done in one step, so no money is lost.",
      },
      {
        from: "examples/lock.qed",
        title: "Lock",
        about: "A lock that any number of workers share.",
      },
      {
        from: skill + "peterson.qed",
        title: "Peterson’s algorithm",
        about: "Mutual exclusion with labelled steps and `leads to`.",
      },
      {
        from: skill + "dining_philosophers.qed",
        title: "Dining philosophers",
        about: "Strong fairness, `progress` and `always possible`.",
      },
      {
        from: skill + "alternating_bit.qed",
        title: "Alternating bit",
        about: "Reliable delivery over channels that lose messages.",
      },
      {
        from: "examples/request_reply.qed",
        title: "Request and reply",
        about: "Fails on purpose. The network may lose a message, and the client waits forever.",
      },
      {
        from: skill + "two_phase_commit.qed",
        title: "Two-phase commit",
        about: "A coordinator, a set of named participants and `broadcast`.",
      },
      {
        from: skill + "client_server_bank.qed",
        title: "Client and server bank",
        about: "Records, `pick`, `match` and a `monitor`.",
      },
    ],
  },
  {
    to: "pattern-examples",
    title: "Pattern examples",
    intro:
      "One model for each built-in [pattern](patterns.md). Each uses `refines` to show that it follows the pattern.",
    models: [
      { from: pattern + "spin_lock.qed", title: "Spin lock", about: "Follows `patterns/lock`." },
      {
        from: pattern + "shared_file.qed",
        title: "Shared file",
        about: "Follows `patterns/read_write_lock`.",
      },
      {
        from: pattern + "connection_pool.qed",
        title: "Connection pool",
        about: "Follows `patterns/semaphore`.",
      },
      {
        from: pattern + "leader_writes.qed",
        title: "Leader writes",
        about: "Follows `patterns/lease`.",
      },
      { from: pattern + "payments.qed", title: "Payments", about: "Follows `patterns/once`." },
      { from: pattern + "webhook.qed", title: "Webhook", about: "Follows `patterns/retry`." },
      { from: pattern + "order.qed", title: "Order", about: "Follows `patterns/saga`." },
      {
        from: pattern + "documents.qed",
        title: "Documents",
        about: "Follows `patterns/permission`.",
      },
    ],
  },
];

/** Some pages under a heading of their own. */
export interface Group {
  label: string;
  items: string[];
}

/** The menu. It follows the reader: learn the idea, connect it to code, use it
 * every day, then look things up. The pages above are under generated/. */
export const menu: { label: string; items: (string | Group)[] }[] = [
  { label: "Start here", items: ["getting-started"] },
  {
    label: "Learn the basics",
    items: [
      "learn/first-file",
      "learn/shape",
      "learn/remember",
      "learn/happen",
      "learn/true",
      "learn/many",
      "learn/talk",
      "learn/prove",
    ],
  },
  {
    label: "Connect your code",
    items: [
      "connect/how",
      "connect/bind",
      "connect/generate-tests",
      "connect/logs",
      "connect/prove",
    ],
  },
  {
    label: "Workflows",
    items: [
      "workflows/find-a-race",
      "workflows/design-first",
      "workflows/start-from-code",
      "workflows/ci",
      "ai",
    ],
  },
  {
    label: "Practical cases",
    items: [
      "cases/which",
      {
        label: "On the screen",
        items: ["cases/old-answer", "cases/same-page", "cases/missed-message"],
      },
      {
        label: "In the database",
        items: [
          "cases/stuck",
          "cases/no-connections",
          "cases/nobody-left",
          "cases/missed-row",
          "cases/just-saved",
          "cases/old-price",
          "cases/new-column",
        ],
      },
      {
        label: "Between computers",
        items: [
          "cases/charge-twice",
          "cases/lost-job",
          "cases/last-seat",
          "cases/cancel-first",
          "cases/one-in-charge",
          "cases/restart",
        ],
      },
    ],
  },
  {
    label: "Guides",
    items: [
      "generated/examples",
      "generated/studio-guide",
      "local-studio",
      "vscode",
      "debug",
      "generated/patterns",
      "generated/pattern-examples",
      "generated/modules",
      "generated/library",
      "generated/induction",
      "generated/refinement",
    ],
  },
  {
    label: "Reference",
    items: [
      "language",
      "language/types",
      "language/variables",
      "language/expressions",
      "language/functions",
      "language/actions",
      "language/actors",
      "language/modules",
      "generated/language/tour",
      "properties",
      "events",
      "generated/messaging",
      "generated/checking",
      "generated/real-code",
      "generated/views",
      "command-line",
      "generated/bindings",
      "generated/native-annotations",
      "generated/attached-models",
      "generated/go",
      "generated/jvm",
      "generated/rust",
      "generated/typescript",
      "glossary",
    ],
  },
  {
    label: "More",
    items: [
      "comparison",
      "generated/tla-export",
      "generated/flow-format",
      "generated/changes",
      "generated/contributing",
    ],
  },
];
