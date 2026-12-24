// Reads Bitbucket Cloud for the local Studio, with the sign-in of Atlassian's
// command line, twg. The answers have the shape of those of GitHub.
import { join } from "node:path";
import {
  largest,
  readQuestion,
  Refusal,
  type Answer,
  type Api,
} from "./local-api.ts";
import {
  at,
  createClient,
  field,
  words,
  type Reply,
  type SignIn,
} from "./local-client.ts";
import type { Run } from "./local-command.ts";

/** twg keeps the token for Bitbucket apart from its sign-in to Atlassian. */
const setUp = "run twg setup bitbucket in a terminal";
/** Without --force, twg keeps a token that Bitbucket still knows. */
const replace = "run twg setup bitbucket --force in a terminal";
const advice = {
  // Windows tells only new terminals where a new program is.
  missing:
    "install Atlassian's twg, run twg login and twg setup bitbucket, and start Studio again from a new terminal window",
  outdated:
    "update twg, which is too old for Studio, and run twg login and twg setup bitbucket in a terminal",
  // twg refuses if there is no sign-in to Atlassian, or if it has ended.
  failed: "run twg login --force and then twg setup bitbucket in a terminal",
};

/** Each page has 100 files, and Bitbucket counts the pages of an hour. */
const pages = 100;
/** Bitbucket gives up on some large repositories unless it looks less deep. */
const depths = [20, 6, 2];
const tooDeep = 555;

/** Bitbucket also tells which commits it could not find. */
const unknownRef = ({ response, body }: Reply) =>
  response.status === 404 &&
  Array.isArray(field(body, "error", "data", "shas"));

export function createBitbucket(
  run: Run,
  {
    api = "https://api.bitbucket.org/2.0",
    /** How long Bitbucket may take for one answer, in milliseconds. */
    patience = 60_000,
  } = {},
): Api {
  async function readSignIn(): Promise<SignIn> {
    const result = await run("twg", [
      "env",
      "--exec",
      "--",
      process.execPath,
      join(import.meta.dirname, "local-token.js"),
    ]);
    if (typeof result === "string") return { advice: advice[result] };
    const line = /^@@(.*)@@\r?$/m.exec(result.output)?.[1];
    const token = field(line ?? "", "token");
    const user = field(line ?? "", "user");
    // twg can be signed in to Atlassian and still have no Bitbucket token.
    if (typeof token !== "string" || !/^[\x21-\x7e]+$/.test(token))
      return { advice: setUp };
    return {
      authorization:
        typeof user === "string" && user
          ? "Basic " + Buffer.from(user + ":" + token).toString("base64")
          : "Bearer " + token,
    };
  }
  const client = createClient({ site: "Bitbucket", readSignIn, patience });

  const help = (known: SignIn) =>
    "To open repositories on Bitbucket, " + (known.advice ?? setUp) + ".";
  const signedOut = (known: SignIn) => new Refusal(401, help(known));

  /** Asks only with a sign-in, since Bitbucket turns away most others. */
  async function ask(url: string, signal: AbortSignal, limit?: number) {
    let known = await client.signIn();
    if (!known.authorization) known = await client.signIn(true);
    if (!known.authorization) throw signedOut(known);
    const reply = await client.ask(
      url,
      "*/*",
      signal,
      limit,
      (reply) =>
        [401, 403, 404, 429].includes(reply.response.status) &&
        !unknownRef(reply),
    );
    // The person may have signed out in the meantime.
    if (!reply.known.authorization) throw signedOut(reply.known);
    return reply;
  }

  function refusal(reply: Reply) {
    const { status } = reply.response;
    if (status === 401)
      return new Refusal(
        401,
        "Bitbucket does not accept the sign-in of twg any more. To renew it, " +
          replace +
          ".",
      );
    if (status === 429)
      return new Refusal(
        429,
        "Bitbucket limits how much one person can read in an hour. Try again later.",
      );
    if (status === 403) {
      const why = words(field(reply.body, "error", "message"));
      return new Refusal(
        403,
        "Bitbucket refuses to show this" +
          (why ? ": " + why.replace(/\.$/, "") : "") +
          ". For a token that may read repositories, " +
          replace +
          ".",
      );
    }
    return client.failure(reply);
  }
  const unclear = () =>
    new Refusal(
      502,
      "Bitbucket gave an answer that Studio does not understand.",
    );

  /** Who is signed in, for the dialog. */
  async function account(signal: AbortSignal): Promise<object> {
    const known = await client.signIn(true);
    if (!known.authorization) return { advice: help(known) };
    const reply = await ask(api + "/user", signal);
    if (reply.response.status === 401) throw refusal(reply);
    // A token can be allowed to read repositories, but not the account.
    const login = reply.response.ok
      ? words(field(reply.body, "display_name"))
      : undefined;
    return login ? { login } : {};
  }

  /**
   * Bitbucket names the next page of a list itself. After a repository was
   * renamed that has another name, but it is always a list of the same commit.
   */
  function isList(url: string, commit: string) {
    if (!URL.canParse(url, api)) return false;
    const base = new URL(api);
    const { origin, pathname } = new URL(url, api);
    const [, start, found] =
      /^(.*)\/repositories\/[^/]+\/[^/]+\/src\/([^/]+)\/$/.exec(pathname) ?? [];
    return (
      origin === base.origin &&
      start === base.pathname.replace(/\/$/, "") &&
      found === commit
    );
  }

  /** Lists all files at a commit, or null if Bitbucket finds that too deep. */
  async function list(
    repo: string,
    commit: string,
    depth: number,
    signal: AbortSignal,
    hidden: Refusal,
  ) {
    const tree: object[] = [];
    let truncated = false;
    let url: unknown =
      repo +
      "/src/" +
      commit +
      "/?" +
      new URLSearchParams({
        max_depth: String(depth),
        pagelen: "100",
        fields: "next,values.path,values.type,values.size,values.attributes",
      }).toString();
    for (let page = 0; typeof url === "string"; page++) {
      if (page === pages) return { tree, truncated: true };
      if (!isList(url, commit)) throw unclear();
      const reply = await ask(url, signal);
      const { status, ok } = reply.response;
      if (status === tooDeep) return null;
      if (status === 404) throw hidden;
      if (!ok) throw refusal(reply);
      const values = field(reply.body, "values");
      if (!Array.isArray(values)) throw unclear();
      for (const value of values as unknown[]) {
        const path = at(value, "path");
        const size = at(value, "size");
        const attributes = at(value, "attributes");
        if (typeof path !== "string") throw unclear();
        if (at(value, "type") === "commit_directory") {
          // What is in here was not listed.
          truncated ||= path.split("/").length >= depth;
          continue;
        }
        const is = (name: string) =>
          Array.isArray(attributes) && attributes.includes(name);
        tree.push({
          path,
          mode: is("link") ? "120000" : "100644",
          type: is("subrepository") ? "commit" : "blob",
          ...(typeof size === "number" ? { size } : {}),
        });
      }
      url = field(reply.body, "next");
    }
    return { tree, truncated };
  }

  return async (path, asked, signal): Promise<Answer> => {
    if (path === "account")
      return { status: 200, body: JSON.stringify(await account(signal)) };
    const question = readQuestion(asked);
    const { owner, name } = question;
    const repo = api + "/repositories/" + owner + "/" + name;
    // Bitbucket does not say whether something is private or not there at all.
    const hidden = (start: string) =>
      new Refusal(
        404,
        start +
          " repository " +
          owner +
          "/" +
          name +
          " that your account can see on Bitbucket.",
      );
    if (path === "commit") {
      let { ref } = question;
      const main = ref === "HEAD";
      if (main) {
        const reply = await ask(repo + "?fields=mainbranch.name", signal);
        if (reply.response.status === 404) throw hidden("No");
        if (!reply.response.ok) throw refusal(reply);
        const branch = field(reply.body, "mainbranch", "name");
        if (typeof branch !== "string")
          throw new Refusal(409, "This repository is empty.");
        ref = branch;
      }
      const reply = await ask(
        repo +
          "/commits?pagelen=1&fields=values.hash&include=" +
          encodeURIComponent(ref),
        signal,
      );
      if (unknownRef(reply))
        throw main
          ? new Refusal(409, "This repository is empty.")
          : new Refusal(422, "");
      if (reply.response.status === 404) throw hidden("No");
      if (!reply.response.ok) throw refusal(reply);
      const commit = field(reply.body, "values", "0", "hash");
      if (typeof commit !== "string") throw unclear();
      return { status: 200, body: commit };
    }
    if (path === "tree") {
      for (const depth of depths) {
        const found = await list(
          repo,
          question.commit,
          depth,
          signal,
          hidden("Bitbucket cannot find this version of"),
        );
        if (found) return { status: 200, body: JSON.stringify(found) };
      }
      throw new Refusal(
        502,
        "This repository is too large for Bitbucket to list its files.",
      );
    }
    if (path === "file") {
      const place = question.path.split("/").map(encodeURIComponent).join("/");
      const reply = await ask(
        repo + "/src/" + question.commit + "/" + place,
        signal,
        largest,
      );
      const { status, ok } = reply.response;
      if (status === 404) throw new Refusal(404, "");
      // Bitbucket sends on to the store of large files, which is elsewhere.
      if (status >= 300 && status < 400) throw new Refusal(415, "");
      if (!ok) throw refusal(reply);
      return { status: 200, body: reply.body };
    }
    throw new Refusal(404, "Studio does not know this question.");
  };
}
