// Reads GitHub for the local Studio, with the sign-in of its command line, gh.
import {
  largest,
  readQuestion,
  Refusal,
  type Answer,
  type Api,
} from "./local-api.ts";
import type { Run } from "./local-command.ts";

interface Token {
  /** Without a token GitHub shows only what is public. */
  value: string | null;
  problem?: keyof typeof advice;
}
interface Reply {
  response: Response;
  body: Buffer;
}

const signIn = "run gh auth login in a terminal";
const advice = {
  missing: "install gh from cli.github.com and " + signIn,
  outdated: "update gh, which is too old for Studio, and " + signIn,
  "signed out": signIn,
};
const adviceFor = ({ problem }: Token) => advice[problem ?? "signed out"];

export function createGitHub(
  run: Run,
  {
    api = "https://api.github.com",
    raw = "https://raw.githubusercontent.com",
    /** How long GitHub may take for one answer, in milliseconds. */
    patience = 60_000,
  } = {},
): Api {
  let token: Promise<Token> | undefined;
  let asking = false;

  async function askForToken(): Promise<Token> {
    // Without the host, gh could answer with the token of a company server.
    const result = await run("gh", [
      "auth",
      "token",
      "--hostname",
      "github.com",
    ]);
    if (result === "missing" || result === "outdated")
      return { value: null, problem: result };
    const value = result === "failed" ? "" : result.output.trim();
    return /^[\x21-\x7e]+$/.test(value)
      ? { value }
      : { value: null, problem: "signed out" };
  }
  /**
   * All questions share one answer of gh, which must not run twice at once.
   * `old` is an answer that will not do any more.
   */
  function currentToken(old?: Promise<Token>) {
    if (token && (token !== old || asking)) return token;
    asking = true;
    token = askForToken().finally(() => {
      asking = false;
    });
    return token;
  }

  async function send(
    url: string,
    accept: string,
    { value }: Token,
    signal: AbortSignal,
    limit: number,
  ): Promise<Reply> {
    let at = url;
    // GitHub sends on those who use the old name of a repository.
    for (let hops = 0; ; hops++) {
      const response = await fetch(at, {
        signal,
        redirect: "manual",
        headers: {
          accept,
          "user-agent": "qedo-studio",
          "x-github-api-version": "2022-11-28",
          ...(value ? { authorization: "Bearer " + value } : {}),
        },
      });
      const next = response.headers.get("location");
      if (response.status < 300 || response.status > 399 || !next || hops > 3)
        return { response, body: await read(response, limit) };
      await response.body?.cancel();
      const target = new URL(next, at);
      // The token must not follow to any other server.
      if (target.origin !== new URL(url).origin)
        throw new Refusal(502, "GitHub sent Studio to another site.");
      at = target.href;
    }
  }

  /**
   * Asks GitHub, and once more if it refuses and gh has another token by now.
   * The person may have signed in, or changed the account, since the last time.
   */
  async function ask(
    address: string | ((known: Token) => string),
    accept: string,
    signal: AbortSignal,
    { limit = Infinity, renewFor = [401] } = {},
  ) {
    let mine = currentToken();
    for (let retried = false; ; retried = true) {
      const known = await mine;
      const url = typeof address === "string" ? api + address : address(known);
      const slow = AbortSignal.timeout(patience);
      let reply: Reply;
      try {
        reply = await send(
          url,
          accept,
          known,
          AbortSignal.any([signal, slow]),
          limit,
        );
      } catch (error) {
        if (error instanceof Refusal) throw error;
        throw new Refusal(
          502,
          slow.aborted
            ? "GitHub took too long to answer. Try again."
            : "Cannot reach GitHub. Check your connection.",
        );
      }
      if (retried || !renewFor.includes(reply.response.status))
        return { ...reply, known };
      mine = currentToken(mine);
      const { value } = await mine;
      if (value === known.value) return { ...reply, known: await mine };
    }
  }

  function refusal({ response, body, known }: Reply & { known: Token }) {
    const { status, headers } = response;
    if (status === 401 && known.value)
      return new Refusal(
        401,
        "GitHub does not accept the sign-in of gh any more. To renew it, " +
          signIn +
          ".",
      );
    const sso = /\burl=(https:\/\/github\.com\/[^\s;,]+)/.exec(
      headers.get("x-github-sso") ?? "",
    )?.[1];
    if (sso)
      return new Refusal(
        403,
        "This organization wants you to approve gh first, at " + sso,
      );
    const reset = Number(headers.get("x-ratelimit-reset"));
    const spent = headers.get("x-ratelimit-remaining") === "0";
    if (
      status === 429 ||
      (status === 403 && (spent || headers.has("retry-after")))
    )
      return new Refusal(
        429,
        "GitHub limits how much one person can read. Try again " +
          (spent && reset
            ? "after " +
              new Date(reset * 1000).toLocaleTimeString([], {
                hour: "2-digit",
                minute: "2-digit",
              })
            : "later") +
          (known.value
            ? "."
            : ", or " + adviceFor(known) + " for a higher limit."),
      );
    if (status === 403) {
      const why = field(body, "message");
      return new Refusal(
        403,
        "GitHub refuses to show this" + (why ? ": " + why : "."),
      );
    }
    return new Refusal(
      502,
      "GitHub answered with error " + status + ". Try again later.",
    );
  }

  /** Who is signed in, for the dialog. */
  async function account(signal: AbortSignal): Promise<object> {
    // The person may have signed in, or out, since the last question.
    const known = await currentToken(token);
    if (!known.value) return { state: known.problem };
    const reply = await ask("/user", "application/vnd.github+json", signal);
    // The tokens of some automatic jobs belong to nobody.
    const login = reply.response.ok ? field(reply.body, "login") : undefined;
    return { state: "ready", ...(login ? { login } : {}) };
  }

  // Whoever opens a repository again may have followed the advice above.
  const opening = { renewFor: [401, 403, 404, 429] };

  return async (path, asked, signal): Promise<Answer> => {
    if (path === "account")
      return {
        status: 200,
        body: JSON.stringify(await account(signal)),
      };
    const question = readQuestion(asked);
    const { owner, name } = question;
    const repo = "/repos/" + owner + "/" + name;
    // GitHub does not say whether something is private or not there at all.
    const hidden = (known: Token, start: string) =>
      new Refusal(
        404,
        known.value
          ? start +
              " repository " +
              owner +
              "/" +
              name +
              " that your account can see."
          : start +
              " public repository " +
              owner +
              "/" +
              name +
              ". To open a private one, " +
              adviceFor(known) +
              ".",
      );
    if (path === "commit") {
      const { ref } = question;
      const reply = await ask(
        // The slashes of a branch are escaped too. Otherwise `feature/status`
        // would ask for the status of `feature`.
        repo + "/commits/" + encodeURIComponent(ref),
        "application/vnd.github.sha",
        signal,
        opening,
      );
      const { status, ok } = reply.response;
      if (ok) return { status: 200, body: reply.body };
      if (status === 422) throw new Refusal(422, "");
      if (status === 409) throw new Refusal(409, "This repository is empty.");
      if (status !== 404) throw refusal(reply);
      throw hidden(reply.known, "No");
    }
    if (path === "tree") {
      const reply = await ask(
        repo + "/git/trees/" + question.commit + "?recursive=1",
        "application/vnd.github+json",
        signal,
        opening,
      );
      if (reply.response.ok) return { status: 200, body: reply.body };
      if (reply.response.status !== 404) throw refusal(reply);
      throw hidden(reply.known, "GitHub cannot find this version of");
    }
    if (path === "file") {
      const at = question.path.split("/").map(encodeURIComponent).join("/");
      const accept = "application/vnd.github.raw+json";
      const reply = await ask(
        // Without a token the API allows 60 requests an hour, which the sources
        // of one model can use up. The other address does not count them.
        ({ value }) =>
          value
            ? api + repo + "/contents/" + at + "?ref=" + question.commit
            : raw + "/" + [owner, name, question.commit, at].join("/"),
        accept,
        signal,
        { limit: largest },
      );
      const { ok, status, headers } = reply.response;
      if (status === 404) throw new Refusal(404, "");
      if (!ok) throw refusal(reply);
      // A folder or a submodule comes as a description of it.
      if (
        reply.known.value &&
        headers.get("content-type")?.split(";")[0] !== accept
      )
        throw new Refusal(404, "");
      return { status: 200, body: reply.body };
    }
    throw new Refusal(404, "Studio does not know this question.");
  };
}

async function read(response: Response, limit: number) {
  const parts: Uint8Array[] = [];
  let size = 0;
  const reader = response.body?.getReader();
  for (let next; (next = await reader?.read()) && !next.done;) {
    size += next.value.byteLength;
    if (size > limit) {
      await reader?.cancel();
      throw new Refusal(413, "");
    }
    parts.push(next.value);
  }
  return Buffer.concat(parts);
}

/** A text in an answer of GitHub, or undefined if it has no such text. */
function field(body: Buffer, name: string) {
  try {
    const data: unknown = JSON.parse(body.toString());
    const value = Object.entries(data ?? {}).find(
      ([key]) => key === name,
    )?.[1] as unknown;
    return typeof value === "string" ? value.slice(0, 200) : undefined;
  } catch {
    return undefined;
  }
}
