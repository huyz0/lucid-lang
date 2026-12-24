// Finds the page that a local Studio shows.
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { join } from "node:path";

export const site = "https://huyz0.github.io/qedo/studio/";

/** Long enough for a slow line. With a saved copy there is no need to wait. */
const patience = { first: 180_000, later: 15_000 };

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
    if (error instanceof Error && "code" in error && error.code === "ENOENT")
      return null;
    throw error;
  }
}

/** A network that wants a sign-in first answers with a page of its own. */
const complete = (text: string) =>
  text.includes("<title>Qedo Studio</title>") &&
  text.trimEnd().endsWith("</html>");

async function download(url: string, wait: number) {
  const response = await fetch(url, { signal: AbortSignal.timeout(wait) });
  if (!response.ok)
    throw Error("It answered with error " + response.status + ".");
  const text = await response.text();
  if (!complete(text)) throw Error("It answered with something else.");
  return text;
}

/**
 * A build in `folder` wins. Otherwise this downloads the page of the site,
 * which is the same file on every system, and keeps a copy for days offline.
 */
export async function findPage(folder: string, url = site): Promise<Page> {
  const built = await existing(join(folder, "dist", "index.html"));
  if (built !== null) return { text: built, from: "your build in dist" };
  const saved = join(folder, ".page", "index.html");
  const copy = await existing(saved);
  const usable = copy !== null && complete(copy);
  let text: string;
  try {
    text = await download(url, usable ? patience.later : patience.first);
  } catch (error) {
    const why = reason(error);
    if (usable)
      return { text: copy, from: "the copy of your last start. " + why };
    throw Error("Cannot download Studio from " + url + ". " + why, {
      cause: error,
    });
  }
  await mkdir(join(folder, ".page"), { recursive: true });
  // Stopping halfway must not leave half a page.
  const part = saved + "." + process.pid;
  await writeFile(part, text);
  await rename(part, saved);
  return { text, from: url };
}

/** `fetch` hides the useful part, such as an unknown host, in the cause. */
function reason(error: unknown) {
  if (!(error instanceof Error)) return String(error);
  if (error.name === "TimeoutError") return "It took too long.";
  return error.cause instanceof Error
    ? "The connection failed: " + error.cause.message
    : error.message;
}
