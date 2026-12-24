// Finds the page that a local Studio shows.
import { mkdir, readFile, rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { site } from "./site.ts";

/**
 * How long to wait for an answer, and then for all of it. Someone with a saved
 * copy should not wait for a dead network, but may have a slow one.
 */
const patience = { first: 60_000, copy: 10_000, rest: 300_000 };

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

/** The page and its version, or null if `known` is still the newest. */
async function download(url: string, wait: number, known: string | null) {
  const stop = new AbortController();
  const limit = (time: number) =>
    setTimeout(() => {
      stop.abort(Error("It took too long."));
    }, time);
  let timer = limit(wait);
  try {
    const response = await fetch(url, {
      signal: stop.signal,
      headers: known ? { "if-none-match": known } : {},
    });
    clearTimeout(timer);
    timer = limit(patience.rest);
    if (known && response.status === 304) return null;
    if (!response.ok)
      throw Error("It answered with error " + response.status + ".");
    const text = await response.text();
    if (!complete(text)) throw Error("It answered with something else.");
    return { text, version: response.headers.get("etag") };
  } finally {
    clearTimeout(timer);
  }
}

/** Keeps the page for the next start. Stopping halfway leaves no half page. */
async function save(folder: string, text: string, version: string | null) {
  const part = join(folder, "part." + process.pid);
  try {
    await mkdir(folder, { recursive: true });
    await writeFile(part, text);
    // A version must never stand beside an older page.
    await rm(join(folder, "version"), { force: true });
    await rename(part, join(folder, "index.html"));
    if (version) await writeFile(join(folder, "version"), version);
  } catch (error) {
    await rm(part, { force: true }).catch(() => undefined);
    throw error;
  }
}

/**
 * A build in `folder` wins. Otherwise this downloads the page of the site,
 * which is the same file on every system, and keeps a copy for days offline.
 */
export async function findPage(folder: string, url = site): Promise<Page> {
  const built = await existing(join(folder, "dist", "index.html"));
  if (built !== null) return { text: built, from: "your build in dist" };
  const saved = join(folder, ".page");
  const text = await existing(join(saved, "index.html"));
  const copy = text !== null && complete(text) ? text : null;
  let page: Awaited<ReturnType<typeof download>>;
  try {
    page = await download(
      url,
      copy === null ? patience.first : patience.copy,
      copy === null ? null : await existing(join(saved, "version")),
    );
  } catch (error) {
    const why = reason(error);
    if (copy !== null)
      return { text: copy, from: "the copy of an earlier start. " + why };
    throw Error("Cannot download Studio from " + url + ". " + why, {
      cause: error,
    });
  }
  if (!page) return { text: copy ?? "", from: url };
  try {
    await save(saved, page.text, page.version);
  } catch (error) {
    // A disk that is full or read-only is no reason to show nothing.
    const why = reason(error);
    return { text: page.text, from: url + ". No copy was kept. " + why };
  }
  return { text: page.text, from: url };
}

/** `fetch` hides the useful part, such as an unknown host, in the cause. */
function reason(error: unknown) {
  if (!(error instanceof Error)) return String(error);
  let { cause } = error;
  // A host with several addresses fails once for each.
  if (cause instanceof AggregateError) cause = cause.errors[0];
  return cause instanceof Error
    ? "The connection failed: " + cause.message
    : error.message;
}
