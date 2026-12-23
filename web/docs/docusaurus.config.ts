import type { Config } from "@docusaurus/types";
import type * as Preset from "@docusaurus/preset-classic";
import { dark, light } from "./src/code-theme.ts";

const github = "https://github.com/huyz0/qedo";
export default {
  title: "Qedo",
  tagline: "Describe how a system behaves, then watch every way it can run.",
  // Follows the browser's own light or dark setting, unlike the logo.
  favicon: "img/favicon.svg",
  url: "https://huyz0.github.io",
  baseUrl: "/qedo/",
  trailingSlash: true,
  onBrokenLinks: "throw",
  onBrokenAnchors: "throw",
  onDuplicateRoutes: "throw",
  // Without cascade layers: their fallback for old browsers outranks custom.css.
  future: { faster: true, v4: { removeLegacyPostBuildHeadAttribute: true } },
  // The copied files are plain Markdown, where `{` and `<` are text.
  markdown: { format: "detect", hooks: { onBrokenMarkdownLinks: "throw" } },
  clientModules: ["./src/prism-qedo.ts"],
  presets: [
    [
      "classic",
      {
        docs: {
          sidebarPath: "./sidebars.ts",
          routeBasePath: "docs",
          editUrl: github + "/edit/main/web/docs/",
        },
        blog: false,
        theme: { customCss: "./src/css/custom.css" },
      } satisfies Preset.Options,
    ],
  ],
  themes: [
    [
      "@easyops-cn/docusaurus-search-local",
      {
        hashed: true,
        indexBlog: false,
        docsRouteBasePath: "docs",
        highlightSearchTermsOnTargetPage: true,
      },
    ],
  ],
  themeConfig: {
    colorMode: { respectPrefersColorScheme: true },
    navbar: {
      title: "Qedo",
      logo: { alt: "", src: "img/logo.svg", srcDark: "img/logo-dark.svg" },
      items: [
        { to: "/docs/getting-started/", label: "Docs", activeBaseRegex: "/docs/(?!examples)" },
        { to: "/docs/examples/", label: "Examples" },
        // Not a page of this site's router, so it needs a full page load.
        { href: "pathname:///qedo/studio/", label: "Studio", target: "_self" },
        { href: github, label: "GitHub", position: "right" },
      ],
    },
    footer: {
      links: [
        { label: "Get started", to: "/docs/getting-started/" },
        { label: "Changes", to: "/docs/changes/" },
        { label: "Report a security problem", href: github + "/blob/main/SECURITY.md" },
        { label: "GitHub", href: github },
      ],
      copyright: "Qedo is free to use under the MIT or Apache 2.0 license.",
    },
    prism: {
      theme: light,
      darkTheme: dark,
      additionalLanguages: ["java", "kotlin", "bash", "json", "toml", "lua"],
    },
  } satisfies Preset.ThemeConfig,
} satisfies Config;
