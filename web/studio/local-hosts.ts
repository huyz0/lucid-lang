// Leads each question to the site that it names.
import { Refusal, type Api } from "./local-api.ts";
import { createBitbucket } from "./local-bitbucket.ts";
import type { Run } from "./local-command.ts";
import { createGitHub } from "./local-github.ts";

export function createApi(
  run: Run,
  at: { github?: string; bitbucket?: string } = {},
): Api {
  const hosts = new Map([
    ["github", createGitHub(run, at.github ? { api: at.github } : {})],
    [
      "bitbucket",
      createBitbucket(run, at.bitbucket ? { api: at.bitbucket } : {}),
    ],
  ]);
  return async (path, asked, signal) => {
    const [host = "", question, ...rest] = path.split("/");
    const ask = hosts.get(host);
    if (!ask || !question || rest.length)
      throw new Refusal(404, "Studio does not know this question.");
    return await ask(question, asked, signal);
  };
}
