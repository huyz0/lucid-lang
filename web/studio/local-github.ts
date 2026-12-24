// Reads GitHub for the local Studio, with the sign-in of its command line, gh.
import {
  largest,
  readQuestion,
  Refusal,
  type Answer,
  type Api,
} from "./local-api.ts";
import {
  createClient,
  field,
  words,
  type Problem,
  type Reply,
  type SignIn,
} from "./local-client.ts";
import type { Run } from "./local-command.ts";

const renew = "run gh auth login in a terminal";
const advice: Record<Problem, string> = {
  // Windows tells only new terminals where a new program is.
  missing:
    "install gh from cli.github.com, run gh auth login, and start Studio again from a new terminal window",
  outdated: "update gh, which is too old for Studio, and " + renew,
  "signed out": renew,
};
const adviceFor = ({ problem }: SignIn) => advice[problem ?? "signed out"];

export function createGitHub(
  run: Run,
  {
    api = "https://api.github.com",
    raw = "https://raw.githubusercontent.com",
    /** How long GitHub may take for one answer, in milliseconds. */
    patience = 60_000,
  } = {},
): Api {
  async function readSignIn(): Promise<SignIn> {
    // Without the host, gh could answer with the token of a company server.
    const result = await run("gh", [
      "auth",
      "token",
      "--hostname",
      "github.com",
    ]);
    if (result === "missing" || result === "outdated")
      return { problem: result };
    const value = result === "failed" ? "" : result.output.trim();
    return /^[\x21-\x7e]+$/.test(value)
      ? { authorization: "Bearer " + value }
      : { problem: "signed out" };
  }
  const { ask, failure, signIn } = createClient({
    site: "GitHub",
    readSignIn,
    headers: { "x-github-api-version": "2022-11-28" },
    patience,
  });

  function refusal(reply: Reply) {
    const { response, body, known } = reply;
    const { status, headers } = response;
    if (status === 401 && known.authorization)
      return new Refusal(
        401,
        "GitHub does not accept the sign-in of gh any more. To renew it, " +
          renew +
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
          (known.authorization
            ? "."
            : ". For a higher limit, " + adviceFor(known) + "."),
      );
    if (status === 403) {
      const why = words(field(body, "message"));
      return new Refusal(
        403,
        "GitHub refuses to show this" + (why ? ": " + why : "."),
      );
    }
    return failure(reply);
  }

  /** Who is signed in, for the dialog. */
  async function account(signal: AbortSignal): Promise<object> {
    // The person may have signed in, or out, since the last question.
    const known = await signIn(true);
    if (!known.authorization) return { state: known.problem };
    const reply = await ask(
      api + "/user",
      "application/vnd.github+json",
      signal,
    );
    if (reply.response.status === 401) throw refusal(reply);
    // The tokens of some automatic jobs belong to nobody.
    const login = reply.response.ok
      ? words(field(reply.body, "login"))
      : undefined;
    return { state: "ready", ...(login ? { login } : {}) };
  }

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
    const hidden = (known: SignIn, start: string) =>
      new Refusal(
        404,
        known.authorization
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
        api + repo + "/commits/" + encodeURIComponent(ref),
        "application/vnd.github.sha",
        signal,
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
        api + repo + "/git/trees/" + question.commit + "?recursive=1",
        "application/vnd.github+json",
        signal,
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
        ({ authorization }) =>
          authorization
            ? api + repo + "/contents/" + at + "?ref=" + question.commit
            : raw + "/" + [owner, name, question.commit, at].join("/"),
        accept,
        signal,
        largest,
      );
      const { ok, status, headers } = reply.response;
      if (status === 404) throw new Refusal(404, "");
      if (!ok) throw refusal(reply);
      // A folder or a submodule comes as a description of it.
      if (
        reply.known.authorization &&
        headers.get("content-type")?.split(";")[0] !== accept
      )
        throw new Refusal(404, "");
      return { status: 200, body: reply.body };
    }
    throw new Refusal(404, "Studio does not know this question.");
  };
}
