// Reads what people type to name a repository.

export type Host = "github" | "bitbucket";
export const hostNames: Record<Host, string> = {
  github: "GitHub",
  bitbucket: "Bitbucket",
};

/** What a reader asks for. `rest` can start with a branch that contains `/`. */
export interface Address {
  host: Host;
  /** On Bitbucket, the workspace. */
  owner: string;
  name: string;
  ref?: string;
  rest?: string[];
}
const plain = /^[\w.-]+$/;
const site = /^(?:www\.)?(github\.com|bitbucket\.org)$/i;
const hostOf = (domain: string): Host =>
  domain.toLowerCase() === "github.com" ? "github" : "bitbucket";
/** `host` is meant by an address that names none. */
export function parseAddress(
  text: string,
  host: Host = "github",
): Address | null {
  const trimmed = text.trim();
  const [, domain, first = "", second, ref] =
    /^(?:(github\.com|bitbucket\.org)\/)?([\w.-]+)\/([\w.-]+)(?:@(\S+))?$/i.exec(
      trimmed,
    ) ?? [];
  if (first && !site.test(first))
    return address(
      domain ? hostOf(domain) : host,
      first,
      second,
      ref ? { ref } : {},
    );
  let url: URL;
  try {
    url = new URL(
      /^https?:\/\//i.test(trimmed) ? trimmed : "https://" + trimmed,
    );
  } catch {
    return null;
  }
  const named = site.exec(url.hostname)?.[1];
  if (!named) return null;
  let parts: string[];
  try {
    parts = url.pathname.split("/").filter(Boolean).map(decodeURIComponent);
  } catch {
    return null;
  }
  const [owner, repo, ...view] = parts;
  return hostOf(named) === "github"
    ? address("github", owner, repo, versionOnGitHub(view))
    : address("bitbucket", owner, repo, versionOnBitbucket(view));
}

type Version = Pick<Address, "ref" | "rest">;
/** What the part of an address after the repository says about the version. */
function versionOnGitHub([view = "", ...rest]: string[]): Version {
  if (!rest.length) return {};
  // The branch may contain `/`, so only GitHub knows where the path starts.
  if (["tree", "blob", "blame", "raw", "edit", "commits"].includes(view))
    return { rest };
  if (view === "commit") return { ref: rest[0] ?? "" };
  if (view === "releases" && rest[0] === "tag" && rest[1])
    return { ref: rest.slice(1).join("/") };
  return {};
}
function versionOnBitbucket([view = "", ...rest]: string[]): Version {
  if (!rest.length) return {};
  if (["src", "raw", "annotate", "history-node"].includes(view))
    return { rest };
  if (view === "branch") return { ref: rest.join("/") };
  if (view === "commits")
    return ["branch", "tag"].includes(rest[0] ?? "") && rest[1]
      ? { ref: rest.slice(1).join("/") }
      : { ref: rest[0] ?? "" };
  return {};
}

function address(
  host: Host,
  owner?: string,
  name?: string,
  version: Version = {},
): Address | null {
  const repo = name?.replace(/\.git$/i, "");
  if (!owner || !repo || !plain.test(owner) || !plain.test(repo)) return null;
  // Dots alone would climb out of the API path.
  if (/^\.+$/.test(owner) || /^\.+$/.test(repo)) return null;
  return { host, owner, name: repo, ...version };
}
