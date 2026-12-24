// Reads what people type to name a repository.

/** What a reader asks for. `rest` can start with a branch that contains `/`. */
export interface Address {
  owner: string;
  name: string;
  ref?: string;
  rest?: string[];
}
const plain = /^[\w.-]+$/;
export function parseAddress(text: string): Address | null {
  const trimmed = text.trim();
  const short = /^([\w.-]+)\/([\w.-]+)(?:@(\S+))?$/.exec(trimmed);
  if (short && !/^(www\.)?github\.com$/i.test(short[1] ?? ""))
    return address(short[1], short[2], short[3]);
  let url: URL;
  try {
    url = new URL(
      /^https?:\/\//i.test(trimmed) ? trimmed : "https://" + trimmed,
    );
  } catch {
    return null;
  }
  if (!/^(www\.)?github\.com$/i.test(url.hostname)) return null;
  let parts: string[];
  try {
    parts = url.pathname.split("/").filter(Boolean).map(decodeURIComponent);
  } catch {
    return null;
  }
  const [owner, name, view, ...rest] = parts;
  const found = address(owner, name);
  if (found && (view === "tree" || view === "blob") && rest.length)
    found.rest = rest;
  return found;
}
function address(owner?: string, name?: string, ref?: string): Address | null {
  const repo = name?.replace(/\.git$/i, "");
  if (!owner || !repo || !plain.test(owner) || !plain.test(repo)) return null;
  // Dots alone would climb out of the API path.
  if (/^\.+$/.test(owner) || /^\.+$/.test(repo)) return null;
  return { owner, name: repo, ...(ref ? { ref } : {}) };
}
