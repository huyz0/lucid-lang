// Finds the page that a local Studio shows.
import { mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { site } from "./site.ts";

/**
 * How long the network may be silent, in milliseconds. Someone with a saved
 * copy should not wait for a dead network, but may have a slow one.
 */
const patience = { first: 60_000, copy: 10_000 };

export interface Page {
  text: string;
  /** Where it came from, for the person who started Studio. */
  from: string;
}

/** The text of a file, or null if there is none. */
async function existing(path: string) {
  try {
    return await readFile(path, "utf8");
  } catch (error) {
    if (
      error instanceof Error &&
      "code" in error &&
      ["ENOENT", "ENOTDIR"].includes(String(error.code))
    )
      return null;
    throw error;
  }
}

/** A network that wants a sign-in first answers with a page of its own. */
const complete = (text: string) =>
  text.includes("<title>Qedo Studio</title>") &&
  text.trimEnd().endsWith("</html>");

interface Version {
  text: string;
  /** What the site calls this version, or "". */
  tag: string;
}

/** The page of the site, or null if `known` is still the newest. */
async function download(
  url: string,
  silence: number,
  known: string,
): Promise<Version | null> {
  const stop = new AbortController();
  const timer = setTimeout(() => {
    stop.abort(Error("It took too long."));
  }, silence);
  try {
    const response = await fetch(url, {
      signal: stop.signal,
      headers: known ? { "if-none-match": known } : {},
    });
    if (known && response.status === 304) return null;
    if (!response.ok)
      throw Error("It answered with error " + response.status + ".");
    const parts: Uint8Array[] = [];
    const reader = response.body?.getReader();
    for (let next; (next = await reader?.read()) && !next.done;) {
      timer.refresh();
      parts.push(next.value);
    }
    const text = Buffer.concat(parts).toString();
    if (!complete(text)) throw Error("It answered with something else.");
    return { text, tag: response.headers.get("etag") ?? "" };
  } finally {
    clearTimeout(timer);
  }
}

/** The copy has its version in the first line, so the two always belong together. */
async function readCopy(path: string): Promise<Version | null> {
  const [tag = "", ...lines] = ((await existing(path)) ?? "").split("\n");
  const text = lines.join("\n");
  return complete(text) && /^((W\/)?"[\x21\x23-\x7e]*")?$/.test(tag)
    ? { text, tag }
    : null;
}
async function saveCopy(folder: string, path: string, page: Version) {
  // Stopping halfway leaves no half page.
  const part = path + "." + process.pid;
  try {
    await mkdir(folder, { recursive: true });
    await writeFile(part, page.tag + "\n" + page.text);
    await rename(part, path);
  } catch (error) {
    await rm(part, { force: true }).catch(() => undefined);
    throw error;
  }
}

/** Older pages copy the address of the local server, with its key, as a link. */
const age = (text: string) =>
  text.includes('<meta name="qedo-local"')
    ? ""
    : " (older than this server, so links that it copies work only here)";

/**
 * A build in `folder` wins. Otherwise this downloads the page of the site,
 * which is the same file on every system, and keeps a copy for days offline.
 */
export async function findPage(
  folder: string,
  url = site,
  silence = patience,
): Promise<Page> {
  const built = await existing(join(folder, "dist", "index.html"));
  if (built !== null)
    return { text: built, from: "your build in dist" + age(built) };
  const saved = join(folder, ".page");
  const file = join(saved, "copy");
  const copy = await readCopy(file);
  let newer: Version | null;
  try {
    newer = await download(
      url,
      copy ? silence.copy : silence.first,
      copy?.tag ?? "",
    );
  } catch (error) {
    const why = reason(error);
    if (copy)
      return {
        text: copy.text,
        from: "the copy of an earlier start" + age(copy.text) + ". " + why,
      };
    throw Error("Cannot download Studio from " + url + ". " + why, {
      cause: error,
    });
  }
  const page = newer ?? copy;
  if (!page) throw Error("Cannot download Studio from " + url + ".");
  const from = url + age(page.text);
  if (newer)
    try {
      await saveCopy(saved, file, newer);
    } catch (error) {
      // A disk that is full or read-only is no reason to show nothing.
      const why = reason(error);
      return { text: page.text, from: from + ". No copy was kept. " + why };
    }
  return { text: page.text, from };
}

/** `fetch` hides the useful part, such as an unknown host, in the cause. */
function reason(error: unknown) {
  if (!(error instanceof Error)) return String(error);
  let { cause } = error;
  // A host with several addresses fails once for each.
  if (cause instanceof AggregateError) cause = cause.errors[0];
  if (!(cause instanceof Error)) return error.message;
  // Node.js does not tell whether the proxy or the site refused.
  const { https_proxy, HTTPS_PROXY } = process.env;
  return (
    "The connection failed: " +
    cause.message +
    (https_proxy || HTTPS_PROXY
      ? ". Check the address, name and password of the proxy in HTTPS_PROXY."
      : "")
  );
}
