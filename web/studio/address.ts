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
/** `host` is meant by an address that names none. */
export function parseAddress(
  text: string,
  host: Host = "github",
): Address | null {
  const trimmed = text.trim();
  const short = /^([\w.-]+)\/([\w.-]+)(?:@(\S+))?$/.exec(trimmed);
  if (short && !site.test(short[1] ?? ""))
    return address(host, short[1], short[2], short[3]);
  let url: URL;
  try {
    url = new URL(
      /^https?:\/\//i.test(trimmed) ? trimmed : "https://" + trimmed,
    );
  } catch {
    return null;
  }
  const named = site.exec(url.hostname)?.[1]?.toLowerCase();
  if (!named) return null;
  let parts: string[];
  try {
    parts = url.pathname.split("/").filter(Boolean).map(decodeURIComponent);
  } catch {
    return null;
  }
  const [owner, repo, view = "", ...rest] = parts;
  const [at, views]: [Host, string[]] =
    named === "github.com"
      ? ["github", ["tree", "blob"]]
      : ["bitbucket", ["src"]];
  const found = address(at, owner, repo);
  if (found && views.includes(view) && rest.length) found.rest = rest;
  return found;
}
function address(
  host: Host,
  owner?: string,
  name?: string,
  ref?: string,
): Address | null {
  const repo = name?.replace(/\.git$/i, "");
  if (!owner || !repo || !plain.test(owner) || !plain.test(repo)) return null;
  // Dots alone would climb out of the API path.
  if (/^\.+$/.test(owner) || /^\.+$/.test(repo)) return null;
  return { host, owner, name: repo, ...(ref ? { ref } : {}) };
}
