// The Markdown files of the repository that the site shows. prepare.ts copies
// them, so each text has one home and the site cannot drift from it.
export interface Page {
  /** Path in the repository. */
  from: string;
  /** Path on the site, without extension. */
  to: string;
  label: string;
  title?: string;
  /** Level 2 sections that matter only to people who work on Qedo. */
  omit?: string[];
}
export interface Example {
  from: string;
  title: string;
  about: string;
}

export const groups: { label: string; pages: Page[] }[] = [
  {
    label: "Language",
    pages: [
      {
        from: "skills/qedo/references/language.md",
        to: "language",
        label: "Language reference",
        title: "Language reference",
      },
      {
        from: "skills/qedo/references/properties.md",
        to: "properties",
        label: "Properties",
        title: "Properties",
      },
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
    ],
  },
  {
    label: "Studio",
    pages: [
      {
        from: "web/studio/README.md",
        to: "studio-guide",
        label: "Studio guide",
        title: "Studio guide",
        omit: ["Publish on GitHub Pages", "Build from a fresh checkout"],
      },
    ],
  },
  {
    label: "Going further",
    pages: [
      { from: "design/modules.md", to: "modules", label: "Modules" },
      { from: "design/library.md", to: "library", label: "Library" },
      { from: "design/induction.md", to: "induction", label: "Proofs for every size" },
      { from: "design/refinement.md", to: "refinement", label: "Refinement" },
      { from: "design/patterns.md", to: "patterns", label: "Patterns" },
      { from: "design/tla-export.md", to: "tla-export", label: "Export to TLA+" },
    ],
  },
  {
    label: "Checking real code",
    pages: [
      {
        from: "skills/qedo/references/conformance.md",
        to: "real-code",
        label: "Overview",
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
        label: "Attached models",
        omit: ["Release plan", "Delivery tasks"],
      },
      {
        from: "design/native-annotations.md",
        to: "native-annotations",
        label: "Native annotations",
        omit: ["Delivery plan"],
      },
      {
        from: "design/implementation-bindings.md",
        to: "implementation-bindings",
        label: "Implementation bindings",
      },
      { from: "design/flow-format.md", to: "flow-format", label: "Adding a language" },
    ],
  },
  {
    label: "Project",
    pages: [
      { from: "CHANGELOG.md", to: "changes", label: "Changes" },
      { from: "CONTRIBUTING.md", to: "contributing", label: "Contributing" },
    ],
  },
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
