// Reads repositories. The published Studio reads public ones straight from
// GitHub, and sends nothing but the name of the repository and of the files. In
// a local Studio the server reads instead, since only it may use a sign-in.
import * as v from "valibot";
import { hostNames, type Address, type Host } from "./address.ts";
import { local } from "./site.ts";

export { hostNames, parseAddress, type Address, type Host } from "./address.ts";

/** GitHub allows few requests without signing in, so opening takes two. */
const api = "https://api.github.com/repos/";
const raw = "https://raw.githubusercontent.com/";
const largest = 1_000_000;
// The local server has limits of its own, and gh may wait for the reader.
const wait = local ? 3_600_000 : 20_000;

export interface Repo {
  host: Host;
  owner: string;
  name: string;
  /** The branch, tag or commit that was asked for. */
  ref: string;
  commit: string;
  /** Sizes of ordinary files by path from the root. */
  files: Map<string, number>;
  /** Symbolic links and submodules, which cannot be read as files. */
  links: Set<string>;
  /** The site left out some files because there are too many. */
  partial: boolean;
  texts: Map<string, Promise<string>>;
}
export interface Origin {
  repo: Repo;
  path: string;
}

/** A file that no later attempt can read, unlike a lost connection. */
export class Unreadable extends Error {}

const encoded = (path: string) =>
  path.split("/").map(encodeURIComponent).join("/");

const stopped =
  "Studio has stopped on your computer. Save your models, run npm start again if no newer one runs, and open the address in the terminal.";

async function request(url: string, signal?: AbortSignal, accept?: string) {
  const limit = AbortSignal.timeout(wait);
  let reply: Reply;
  try {
    const response = await fetch(url, {
      signal: signal ? AbortSignal.any([signal, limit]) : limit,
      credentials: "omit",
      referrerPolicy: "no-referrer",
      ...(accept ? { headers: { accept } } : {}),
    });
    // A connection can also drop while the body arrives.
    reply = { response, body: await response.arrayBuffer() };
  } catch (error) {
    if (signal?.aborted) throw error;
    throw Error(
      local
        ? stopped
        : limit.aborted
          ? "GitHub took too long to answer. Try again."
          : "Cannot reach GitHub. Check your connection.",
    );
  }
  // A newer Studio at the same port does not know the key of this page.
  if (local && !reply.response.headers.has("x-qedo-studio"))
    throw Error(stopped);
  return reply;
}

interface Reply {
  response: Response;
  body: ArrayBuffer;
}
function refusal({ response, body }: Reply) {
  const { status, headers } = response;
  // The local server knows more, such as who is signed in.
  if (local) return Error(new TextDecoder().decode(body));
  if (status !== 403 && status !== 429)
    return Error("GitHub answered with error " + status + ". Try again later.");
  const reset = Number(headers.get("x-ratelimit-reset"));
  const when =
    headers.get("x-ratelimit-remaining") === "0" && reset
      ? "after " +
        new Date(reset * 1000).toLocaleTimeString([], {
          hour: "2-digit",
          minute: "2-digit",
        })
      : "later";
  return Error(
    "GitHub limits how much visitors can read without signing in. Try again " +
      when +
      ".",
  );
}

/** The same question for the local server, or for GitHub. */
const where = (
  question: "commit" | "tree" | "file",
  { host, owner, name }: Address,
  asked: Record<string, string>,
  direct: string,
) =>
  local
    ? host +
      "/" +
      question +
      "?" +
      new URLSearchParams({ owner, name, ...asked }).toString()
    : direct;

const sha = /^[0-9a-f]{40}$/;
/** The commit that a branch, tag or commit names, or null if none has it. */
async function commitOf(at: Address, ref: string, signal?: AbortSignal) {
  if (sha.test(ref)) return ref;
  // The slashes of a branch are escaped too. Otherwise `feature/status` would
  // ask for the status of `feature`.
  const reply = await request(
    where(
      "commit",
      at,
      { ref },
      api + at.owner + "/" + at.name + "/commits/" + encodeURIComponent(ref),
    ),
    signal,
    "application/vnd.github.sha",
  );
  const { response, body } = reply;
  if (response.ok) {
    const commit = new TextDecoder().decode(body).trim();
    if (sha.test(commit)) return commit;
    throw Error("GitHub gave an answer that Studio does not understand.");
  }
  if (response.status === 422) return null;
  if (local) throw refusal(reply);
  if (response.status === 404)
    throw Error(
      "No public repository " +
        at.owner +
        "/" +
        at.name +
        ". Studio cannot open private ones here.",
    );
  if (response.status === 409) throw Error("This repository is empty.");
  throw refusal(reply);
}

const treeSchema = v.object({
  truncated: v.boolean(),
  tree: v.array(
    v.object({
      path: v.string(),
      mode: v.string(),
      type: v.string(),
      size: v.exactOptional(v.number()),
    }),
  ),
});

/** Opens a repository at one commit, and says which path the address names. */
export async function openRepo(
  at: Address,
  signal?: AbortSignal,
): Promise<Origin> {
  let ref = at.ref ?? "HEAD",
    path = "",
    commit: string | null = null;
  if (at.rest) {
    // `tree/a/b/c` may be branch `a` with folder `b/c`, or branch `a/b`.
    // A few tries are enough, and each one counts against the limit.
    for (let n = 1; n <= Math.min(at.rest.length, 4) && !commit; n++) {
      ref = at.rest.slice(0, n).join("/");
      path = at.rest.slice(n).join("/");
      commit = await commitOf(at, ref, signal);
    }
    if (!commit) ref = at.rest.join("/");
  } else commit = await commitOf(at, ref, signal);
  if (!commit)
    throw Error("There is no branch, tag or commit " + ref + " there.");

  const reply = await request(
    where(
      "tree",
      at,
      { commit },
      api + at.owner + "/" + at.name + "/git/trees/" + commit + "?recursive=1",
    ),
    signal,
  );
  const { response, body } = reply;
  if (response.status === 404 && !local)
    throw Error("GitHub cannot find this repository at " + ref + ".");
  if (!response.ok) throw refusal(reply);
  const data: unknown = JSON.parse(new TextDecoder().decode(body));
  if (!v.is(treeSchema, data))
    throw Error("GitHub gave an answer that Studio does not understand.");
  const files = new Map<string, number>(),
    links = new Set<string>();
  for (const { path: file, mode, type, size } of data.tree)
    if (type === "blob" && mode !== "120000") files.set(file, size ?? 0);
    else if (type !== "tree") links.add(file);
  return {
    path,
    repo: {
      host: at.host,
      owner: at.owner,
      name: at.name,
      ref,
      commit,
      files,
      links,
      partial: data.truncated,
      texts: new Map(),
    },
  };
}

/** The text of a file. Each is read once, since a commit never changes. */
export function readText(repo: Repo, path: string): Promise<string> {
  const known = repo.texts.get(path);
  if (known) return known;
  const text = download(repo, path);
  repo.texts.set(path, text);
  // A failure may pass, so the next reader tries again.
  text.catch(() => repo.texts.delete(path));
  return text;
}
async function download(repo: Repo, path: string) {
  const size = repo.files.get(path);
  if (repo.links.has(path))
    throw new Unreadable(
      path + " is a link or a submodule, which Studio cannot follow",
    );
  const missing = "there is no " + path + " in the repository";
  const lfs = path + " is kept in Git LFS, which Studio cannot read";
  const large = path + " is larger than 1 MB";
  // A shortened list does not show that a file is missing. A path with dots
  // would lead to another repository, and GitHub never lists one.
  const odd = path.split("/").some((part) => /^\.{0,2}$/.test(part));
  if (size === undefined && (odd || !repo.partial))
    throw new Unreadable(missing);
  if (size !== undefined && size > largest) throw new Unreadable(large);
  const reply = await request(
    where(
      "file",
      repo,
      { commit: repo.commit, path },
      raw +
        [repo.owner, repo.name, repo.commit].join("/") +
        "/" +
        encoded(path),
    ),
  );
  const { response, body } = reply;
  if (response.status === 404) {
    // It was in the list, so the sign-in must have changed since.
    if (local && size !== undefined)
      throw Error(
        hostNames[repo.host] +
          " does not show " +
          path +
          " to you any more. Check your sign-in.",
      );
    throw new Unreadable(missing);
  }
  if (response.status === 413) throw new Unreadable(large);
  if (response.status === 415) throw new Unreadable(lfs);
  if (!response.ok) throw refusal(reply);
  if (body.byteLength > largest) throw new Unreadable(large);
  let text: string;
  try {
    text = new TextDecoder("utf-8", { fatal: true }).decode(body);
  } catch {
    throw new Unreadable(path + " is not a UTF-8 text file");
  }
  if (text.includes("\0"))
    throw new Unreadable(path + " is not a UTF-8 text file");
  if (text.startsWith("version https://git-lfs.github.com/"))
    throw new Unreadable(lfs);
  return text.replace(/\r\n?/g, "\n");
}

/** A path relative to the folder of `from`, or null outside the repository. */
export function resolvePath(from: string, path: string) {
  if (path.startsWith("/") || path.includes("\\")) return null;
  const parts = from.split("/").slice(0, -1);
  for (const part of path.split("/"))
    if (part === "..") {
      if (!parts.pop()) return null;
    } else if (part && part !== ".") parts.push(part);
  return parts.join("/");
}

// The command line skips the same folders.
const skipped =
  /(^|\/)(\.git|\.gradle|\.idea|vendor|node_modules|target|build|dist|out)\//;
const trial = /(^|\/)(tests?|testdata|fixtures?|cases|bench(marks?)?)(\/|$)/i;

/** Models by folder. Folders of tests come last. */
export function modelFolders(repo: Repo) {
  const folders = new Map<string, string[]>();
  for (const path of repo.files.keys()) {
    if (!/\.qed$/i.test(path) || skipped.test(path)) continue;
    const folder = path.slice(0, Math.max(0, path.lastIndexOf("/")));
    const models = folders.get(folder);
    if (models) models.push(path);
    else folders.set(folder, [path]);
  }
  return [...folders].sort(
    ([a], [b]) =>
      Number(trial.test(a)) - Number(trial.test(b)) || (a < b ? -1 : 1),
  );
}

/** What to type to open the same version again. */
export const addressOf = ({ owner, name, ref }: Address) =>
  owner + "/" + name + (ref && ref !== "HEAD" ? "@" + ref : "");

export const shortName = (repo: Repo) =>
  repo.owner + "/" + repo.name + " at " + repo.commit.slice(0, 7);

/** Where its site shows a file, at the commit that was read. */
export const pageOf = ({ repo, path }: Origin, line?: number) =>
  repo.host === "bitbucket"
    ? "https://bitbucket.org/" +
      [repo.owner, repo.name, "src", repo.commit, encoded(path)].join("/") +
      (line ? "#lines-" + line : "")
    : "https://github.com/" +
      [repo.owner, repo.name, "blob", repo.commit, encoded(path)].join("/") +
      (line ? "#L" + line : "");

/** For the published Studio, which opens only GitHub. */
export const linkTo = ({ repo, path }: Origin) =>
  "#" +
  new URLSearchParams({
    repo: repo.owner + "/" + repo.name,
    ref: repo.commit,
    model: path,
  }).toString();

const accountSchema = v.object({
  login: v.exactOptional(v.string()),
  /** How to sign in, for someone who is not. */
  advice: v.exactOptional(v.string()),
});
/** Who the local server is on a site. */
export async function account(host: Host, signal: AbortSignal) {
  const reply = await request(host + "/account", signal);
  if (!reply.response.ok) throw refusal(reply);
  return v.parse(
    accountSchema,
    JSON.parse(new TextDecoder().decode(reply.body)),
  );
}
