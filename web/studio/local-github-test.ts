import assert from "node:assert/strict";
import { chmod, mkdtemp, rm, writeFile } from "node:fs/promises";
import { createServer, type RequestListener } from "node:http";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { largest, Refusal, type Api } from "./local-api.ts";
import { run, type Result, type Run } from "./local-command.ts";
import { createGitHub } from "./local-github.ts";

export const commit = "0123456789abcdef0123456789abcdef01234567";
const raw = "application/vnd.github.raw+json; charset=utf-8";

/** GitHub with one private repository, a/b, that only `secret` may see. */
export function fakeGitHub(files: Record<string, string>) {
  const requests: string[] = [];
  const answer: RequestListener = (request, response) => {
    const { pathname, searchParams } = new URL(
      request.url ?? "",
      "http://localhost",
    );
    const signed = request.headers.authorization;
    // Files that everyone may see, at the address that needs no token.
    if (pathname.startsWith("/raw/")) {
      const open = pathname === "/raw/a/open/" + commit + "/x%20y/z";
      response.writeHead(!signed && open ? 200 : 404).end("public");
      return;
    }
    requests.push(pathname);
    const reply = (status: number, body = "{}", headers = {}) =>
      response.writeHead(status, headers).end(body);
    if (signed && signed !== "Bearer secret") {
      reply(401);
      return;
    }
    if (pathname === "/user") {
      reply(200, '{"login":"mira"}');
      return;
    }
    const [, , owner, name, question, ...rest] = pathname.split("/");
    if (owner !== "a" || name !== "b" || !signed) {
      reply(404);
      return;
    }
    const last = decodeURIComponent(rest.join("/"));
    // GitHub takes `feature/status` for a question about `feature`.
    if (question === "commits")
      if (rest.length > 1) reply(404);
      else if (last === "empty") reply(409);
      else if (["HEAD", "main", "feature/x"].includes(last)) reply(200, commit);
      else reply(422);
    else if (question === "git")
      reply(
        200,
        JSON.stringify({
          truncated: false,
          tree: Object.entries(files)
            .map(([path, text]) => ({
              path,
              mode: "100644",
              type: "blob",
              size: text.length,
            }))
            .filter(
              ({ path }) =>
                searchParams.has("recursive") || !path.includes("/"),
            ),
        }),
      );
    else if (searchParams.get("ref") === commit && files[last] !== undefined)
      reply(200, files[last], { "content-type": raw });
    else reply(404);
  };
  return { answer, requests };
}

/** Runs `use` with the address of a server that answers in the given way. */
export async function withServer(
  answer: RequestListener,
  use: (address: string) => Promise<void>,
) {
  const server = createServer(answer);
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  const at = server.address();
  assert.ok(at && typeof at === "object");
  try {
    await use("http://127.0.0.1:" + at.port);
  } finally {
    server.closeAllConnections();
    server.close();
  }
}

const never = new AbortController().signal;
/** The answer to a question, or how it was refused. */
export async function outcome(
  api: Api,
  path: string,
  asked: Record<string, string> = {},
) {
  try {
    const { status, body } = await api(
      path,
      new URLSearchParams({ owner: "a", name: "b", ...asked }),
      never,
    );
    return [status, Buffer.from(body).toString()];
  } catch (error) {
    assert.ok(error instanceof Refusal, String(error));
    assert.ok(!error.message.includes("secret"), error.message);
    return [error.status, error.message];
  }
}
/** The advice of an answer about the account, which then names nobody. */
export function adviceIn(account: unknown) {
  const [, advice] = /^\{"advice":"([^"]*)"\}$/.exec(String(account)) ?? [];
  return advice ?? "";
}
export const says =
  (...results: Result[]): Run =>
  () =>
    Promise.resolve(
      results.length > 1
        ? (results.shift() ?? "failed")
        : (results[0] ?? "failed"),
    );
const token = { output: "secret\n" };

export async function testGitHub() {
  const { answer, requests } = fakeGitHub({ "my specs/#1?.qed": "ä" });
  await withServer(answer, async (address) => {
    const signed = createGitHub(says(token), { api: address });
    assert.deepEqual(await outcome(signed, "account"), [
      200,
      '{"login":"mira"}',
    ]);
    for (const ref of ["HEAD", "feature/x"])
      assert.deepEqual(await outcome(signed, "commit", { ref }), [200, commit]);
    for (const ref of ["gone", "", "..", "../../../user", "a//b", "."])
      assert.deepEqual(await outcome(signed, "commit", { ref }), [422, ""]);
    assert.deepEqual(await outcome(signed, "commit", { ref: "empty" }), [
      409,
      "This repository is empty.",
    ]);
    const [, tree] = await outcome(signed, "tree", { commit });
    assert.match(String(tree), /"my specs\/#1\?\.qed"/);
    const path = "my specs/#1?.qed";
    assert.deepEqual(await outcome(signed, "file", { commit, path }), [
      200,
      "ä",
    ]);

    // Nothing that a page can ask leaves the repository that it names.
    requests.length = 0;
    for (const path of ["", "..", "../x", "x/../../y", "x//y", "./x", "x/"])
      assert.deepEqual(await outcome(signed, "file", { commit, path }), [
        404,
        "",
      ]);
    for (const other of ["main", commit + "/..", commit.slice(1), ""])
      for (const question of ["tree", "file"]) {
        const asked = { commit: other, path: "x" };
        assert.equal((await outcome(signed, question, asked))[0], 400);
      }
    for (const name of ["..", ".", "", "b/c", "b?x", "b#x", "b%2f"])
      for (const asked of [{ name }, { owner: name }])
        assert.equal(
          (await outcome(signed, "commit", { ref: "main", ...asked }))[0],
          400,
        );
    assert.equal((await outcome(signed, "user"))[0], 404);
    assert.deepEqual(requests, []);

    assert.deepEqual(
      await outcome(signed, "commit", { name: "c", ref: "main" }),
      [404, "No repository a/c that your account can see."],
    );
    // A link that names a commit asks for no branch first.
    assert.deepEqual(await outcome(signed, "tree", { name: "c", commit }), [
      404,
      "GitHub cannot find this version of repository a/c that your account can see.",
    ]);
    // Without a sign-in only public repositories are there.
    for (const [result, advice] of [
      ["missing", /install gh.*gh auth login.*new terminal window\.$/],
      ["outdated", /update gh.*gh auth login in a terminal\.$/],
      ["failed", /run gh auth login in a terminal\.$/],
      [{ output: "\n" }, /run gh auth login in a terminal\.$/],
      [{ output: "two words" }, /run gh auth login in a terminal\.$/],
      [{ output: "a\r\nx: y" }, /run gh auth login in a terminal\.$/],
    ] as const) {
      const api = createGitHub(says(result), {
        api: address,
        raw: address + "/raw",
      });
      const [, account] = await outcome(api, "account");
      assert.match(adviceIn(account), advice);
      const [status, message] = await outcome(api, "commit", { ref: "main" });
      assert.equal(status, 404);
      assert.match(String(message), /No public repository.*gh auth login/);
      const asked = { name: "open", commit, path: "x y/z" };
      assert.deepEqual(await outcome(api, "file", asked), [200, "public"]);
      const [, unseen] = await outcome(api, "tree", { commit });
      assert.match(String(unseen), /public repository a\/b.*gh auth login/);
    }

    // A token that ran out is replaced once.
    const renewed = createGitHub(says({ output: "old" }, token), {
      api: address,
    });
    assert.equal((await outcome(renewed, "commit", { ref: "main" }))[0], 200);
    requests.length = 0;
    const ended = createGitHub(says({ output: "old" }), { api: address });
    const [status, message] = await outcome(ended, "commit", { ref: "main" });
    assert.equal(status, 401);
    assert.match(String(message), /gh auth login/);
    assert.equal(requests.length, 1);
    assert.equal((await outcome(ended, "account"))[0], 401);

    // Whoever signs in, or changes the account, only has to try again.
    for (const before of ["failed", { output: "old" }] as const)
      for (const question of ["commit", "tree", "file"]) {
        const asked = { ref: "main", commit, path: "my specs/#1?.qed" };
        const api = createGitHub(says(before, before, token), {
          api: address,
          raw: address + "/raw",
        });
        assert.notEqual((await outcome(api, question, asked))[0], 200);
        assert.equal((await outcome(api, question, asked))[0], 200);
      }
  });

  await testCommand();
  await testAnswers();
}

async function testCommand() {
  // However many questions wait for it, gh runs once at a time.
  const calls: string[][] = [];
  let running = 0;
  const slow: Run = async (program, args) => {
    assert.equal(++running, 1);
    calls.push([program, ...args]);
    await new Promise((resolve) => setTimeout(resolve, 30));
    running--;
    return token;
  };
  await withServer(fakeGitHub({}).answer, async (address) => {
    const api = createGitHub(slow, { api: address });
    await Promise.all([
      outcome(api, "commit", { ref: "main" }),
      outcome(api, "account"),
      outcome(api, "tree", { commit }),
      outcome(api, "account"),
    ]);
    const command = ["gh", "auth", "token", "--hostname", "github.com"];
    assert.deepEqual(calls, [command]);
    // A new look at the account notices another sign-in.
    await outcome(api, "account");
    assert.equal(calls.length, 2);
    await outcome(api, "tree", { commit });
    assert.equal(calls.length, 2);
  });

  assert.equal(await run("qedo-no-such-program", []), "missing");
  assert.equal(
    await run(process.execPath, ["-e", "process.exit(3)"]),
    "failed",
  );
  // What gh 2.4 and twg 1.2 print.
  for (const old of [
    "unknown flag: --hostname",
    "error: unknown option '--exec'",
  ])
    assert.equal(
      await run(process.execPath, [
        "-e",
        "console.error(" + JSON.stringify(old) + "); process.exit(1)",
      ]),
      "outdated",
    );
  assert.deepEqual(
    await run(process.execPath, [
      "-e",
      "process.stdin.on('end', () => console.log(process.cwd())).resume()",
    ]).then((result) => typeof result === "object" && !!result.output.trim()),
    true,
  );
  // Windows starts only real programs by name, so a script cannot stand in.
  if (process.platform === "win32") return;
  const folder = await mkdtemp(join(tmpdir(), "qedo gh "));
  const { PATH } = process.env;
  try {
    const gh = join(folder, "gh");
    await writeFile(gh, '#!/bin/sh\necho "$*"\n');
    await chmod(gh, 0o755);
    process.env.PATH = folder + delimiter + (PATH ?? "");
    assert.deepEqual(await run("gh", ["auth", "token"]), {
      output: "auth token\n",
    });
  } finally {
    process.env.PATH = PATH;
    await rm(folder, { recursive: true });
  }
}

/** Answers of GitHub that are rare, or that nobody should trust. */
async function testAnswers() {
  const other: string[] = [];
  await withServer(
    (request, response) => {
      other.push(request.headers.authorization ?? "none");
      response.end(commit);
    },
    async (elsewhere) => {
      const reset = String(Date.UTC(2030, 0, 1) / 1000);
      const cases: [number, Record<string, string>, string, number, RegExp][] =
        [
          [301, { location: elsewhere + "/x" }, "", 502, /another site/],
          [
            403,
            {
              "x-github-sso": "required; url=https://github.com/orgs/x/sso?a=b",
            },
            "",
            403,
            /approve gh first, at https:\/\/github\.com\/orgs\/x\/sso\?a=b$/,
          ],
          [
            403,
            { "x-github-sso": "required; url=https://evil.test/" },
            "",
            403,
            /^GitHub refuses to show this\.$/,
          ],
          [
            403,
            { "x-ratelimit-remaining": "0", "x-ratelimit-reset": reset },
            "",
            429,
            /Try again after .*\d\d/,
          ],
          [403, { "retry-after": "60" }, "", 429, /Try again later\.$/],
          [429, {}, "", 429, /Try again later\.$/],
          [403, {}, '{"message":"No."}', 403, /show this: No\.$/],
          [403, {}, "null", 403, /show this\.$/],
          [500, {}, "", 502, /error 500/],
        ];
      for (const [sent, headers, body, status, text] of cases)
        await withServer(
          (_, response) => response.writeHead(sent, headers).end(body),
          async (address) => {
            const api = createGitHub(says(token), { api: address });
            for (const question of ["commit", "tree", "file"]) {
              const asked = { ref: "main", commit, path: "x" };
              const [found, message] = await outcome(api, question, asked);
              assert.equal(found, status);
              assert.match(String(message), text);
            }
          },
        );
      assert.deepEqual(other, []);
    },
  );
  // Another account may see more, or have requests left.
  for (const status of [403, 429])
    await withServer(
      (request, response) => {
        const old = request.headers.authorization === "Bearer old";
        response.writeHead(old ? status : 200).end(commit);
      },
      async (address) => {
        const run = says({ output: "old" }, token);
        const api = createGitHub(run, { api: address });
        const found = await outcome(api, "commit", { ref: "main" });
        assert.deepEqual(found, [200, commit]);
      },
    );
  // A repository that was renamed is found under its old name.
  await withServer(
    (request, response) => {
      if (request.url === "/repositories/7") response.end(commit);
      else response.writeHead(301, { location: "/repositories/7" }).end();
    },
    async (address) => {
      const api = createGitHub(says(token), { api: address });
      const found = await outcome(api, "commit", { ref: "main" });
      assert.deepEqual(found, [200, commit]);
    },
  );
  await withServer(
    (_, response) => response.writeHead(301, { location: "/again" }).end(),
    async (address) => {
      const api = createGitHub(says(token), { api: address });
      const [status] = await outcome(api, "commit", { ref: "main" });
      assert.equal(status, 502);
    },
  );
  const files: [Record<string, string>, string, number][] = [
    [{ "content-type": raw }, "x".repeat(largest), 200],
    [{ "content-type": raw }, "x".repeat(largest + 1), 413],
    [{ "content-type": "application/json; charset=utf-8" }, "[]", 404],
    [{}, "x", 404],
  ];
  for (const [headers, body, status] of files)
    await withServer(
      (_, response) => response.writeHead(200, headers).end(body),
      async (address) => {
        const api = createGitHub(says(token), { api: address });
        const [found] = await outcome(api, "file", { commit, path: "x" });
        assert.equal(found, status);
      },
    );
  await withServer(
    () => undefined,
    async (address) => {
      const api = createGitHub(says(token), { api: address, patience: 50 });
      const [status, message] = await outcome(api, "tree", { commit });
      assert.equal(status, 502);
      assert.match(String(message), /took too long/);
    },
  );
  let closed = "";
  await withServer(
    () => undefined,
    (address) => {
      closed = address;
      return Promise.resolve();
    },
  );
  const [status, message] = await outcome(
    createGitHub(says(token), { api: closed }),
    "tree",
    { commit },
  );
  assert.equal(status, 502);
  assert.match(String(message), /Cannot reach GitHub/);
}
