import assert from "node:assert/strict";
import { chmod, mkdir, mkdtemp, rename, rm, writeFile } from "node:fs/promises";
import type { RequestListener } from "node:http";
import { tmpdir } from "node:os";
import { delimiter, join, relative } from "node:path";
import { largest } from "./local-api.ts";
import { createBitbucket } from "./local-bitbucket.ts";
import { createApi } from "./local-hosts.ts";
import { run, type Result, type Run } from "./local-command.ts";
import {
  adviceIn,
  commit,
  outcome,
  says,
  withServer,
} from "./local-github-test.ts";

/** What local-token.js prints, after something that twg says. */
export const signedIn = (token = "secret", user?: string): Result => ({
  output: "Hello\n@@" + JSON.stringify({ token, user }) + "@@\n",
});
const mira =
  "Basic " + Buffer.from("mira@acme.example:secret").toString("base64");
const file = (path: string, size: number, ...attributes: string[]) => ({
  path,
  type: "commit_file",
  size,
  attributes,
});

const branches = ["main", "feature/x", "fix#12", "a&b=c", "50%", "a+b", "ü"];

/** Bitbucket with one private repository, a/b, on branch `main`. */
export function fakeBitbucket(
  files: Record<string, string>,
  ...attributes: string[]
) {
  const requests: string[] = [];
  const answer: RequestListener = (request, response) => {
    const url = new URL(
      request.url ?? "",
      "http://" + (request.headers.host ?? ""),
    );
    const { pathname, searchParams } = url;
    requests.push(pathname + url.search);
    const fields = searchParams.get("fields")?.split(",");
    const reply = (status: number, body: unknown = {}, headers = {}) =>
      response
        .writeHead(status, headers)
        .end(typeof body === "string" ? body : JSON.stringify(body));
    const { authorization } = request.headers;
    if (authorization !== mira && authorization !== "Bearer secret") {
      reply(401);
      return;
    }
    const start = "/repositories/a/b";
    if (pathname === "/user") reply(200, { display_name: "Mira K" });
    else if (pathname === start) reply(200, { mainbranch: { name: "main" } });
    else if (pathname === start + "/commits") {
      const ref = searchParams.get("include") ?? "";
      if (branches.includes(ref)) reply(200, { values: [{ hash: commit }] });
      else reply(404, { error: { data: { shas: [ref] } } });
    } else if (pathname === start + "/src/" + commit + "/") {
      // Two files on each page.
      const from = Number(searchParams.get("page") ?? 0);
      const all = Object.entries(files);
      const next = new URL(url);
      next.searchParams.set("page", String(from + 2));
      reply(200, {
        values: all
          .slice(from, from + 2)
          .map(([path, text]) => file(path, text.length, ...attributes))
          .map((value) =>
            Object.fromEntries(
              Object.entries(value).filter(([key]) =>
                fields?.includes("values." + key),
              ),
            ),
          ),
        ...(from + 2 < all.length ? { next: next.href } : {}),
      });
    } else if (pathname.startsWith(start + "/src/" + commit + "/")) {
      const path = pathname.slice((start + "/src/" + commit + "/").length);
      const text = files[decodeURIComponent(path)];
      if (text === undefined) reply(404);
      else reply(200, text);
    } else reply(404, "<html>", { "content-type": "text/html" });
  };
  return { answer, requests };
}

export async function testBitbucket() {
  const path = "my specs/#1?.qed";
  const { answer, requests } = fakeBitbucket(
    { x: "1", y: "2", [path]: "ä" },
    "link",
  );
  await withServer(answer, async (api) => {
    for (const user of [undefined, "mira@acme.example"]) {
      const signed = createBitbucket(says(signedIn("secret", user)), { api });
      assert.deepEqual(await outcome(signed, "account"), [
        200,
        '{"login":"Mira K"}',
      ]);
      for (const ref of ["HEAD", ...branches])
        assert.deepEqual(await outcome(signed, "commit", { ref }), [
          200,
          commit,
        ]);
      for (const ref of ["gone", "", "..", "../../../user"])
        assert.deepEqual(await outcome(signed, "commit", { ref }), [422, ""]);
      const [, tree] = await outcome(signed, "tree", { commit });
      assert.deepEqual(JSON.parse(String(tree)), {
        tree: ["x", "y", path].map((path) => ({
          path,
          mode: "120000",
          type: "blob",
          size: 1,
        })),
        truncated: false,
      });
      assert.deepEqual(await outcome(signed, "file", { commit, path }), [
        200,
        "ä",
      ]);
      assert.deepEqual(await outcome(signed, "file", { commit, path: "z" }), [
        404,
        "",
      ]);
      const other = { name: "c", ref: "main", commit };
      for (const question of ["commit", "tree"]) {
        const [status, message] = await outcome(signed, question, other);
        assert.equal(status, 404);
        assert.match(String(message), /repository a\/c that your account can/);
      }
      requests.length = 0;
      for (const path of ["", "..", "../x", "x/../../y", "x//y", "x/"])
        assert.equal((await outcome(signed, "file", { commit, path }))[0], 404);
      assert.equal((await outcome(signed, "tree", { commit: "main" }))[0], 400);
      assert.equal((await outcome(signed, "tree", { name: ".." }))[0], 400);
      assert.equal((await outcome(signed, "user"))[0], 404);
      assert.deepEqual(requests, []);
    }

    // Without a token nothing is asked.
    // The last case is a twg that is signed in to Atlassian only.
    const login = /run twg login --force and then twg setup bitbucket in/;
    const setUp = /Bitbucket, run twg setup bitbucket in a terminal\.$/;
    for (const [result, advice] of [
      [
        "missing",
        /install.*twg login.*setup bitbucket.*new terminal window\.$/,
      ],
      ["outdated", /update twg.*twg login.*setup bitbucket in a terminal\.$/],
      ["failed", login],
      [{ output: "secret" }, setUp],
      [signedIn("a\r\nx: y"), setUp],
      [{ output: "@@{}@@" }, setUp],
    ] as const) {
      const signedOut = createBitbucket(says(result), { api });
      const [, account] = await outcome(signedOut, "account");
      assert.match(adviceIn(account), advice);
      for (const question of ["commit", "tree", "file"]) {
        const asked = { ref: "main", commit, path: "x" };
        const [status, message] = await outcome(signedOut, question, asked);
        assert.equal(status, 401);
        assert.match(String(message), advice);
      }
    }
    assert.deepEqual(requests, []);

    // Whoever signs in or renews the token only has to try again.
    const old = signedIn("old");
    for (const before of ["failed", old] as const) {
      const again = createBitbucket(says(before, before, signedIn()), { api });
      const [status, message] = await outcome(again, "tree", { commit });
      assert.equal(status, 401);
      assert.match(String(message), /run twg /);
      assert.equal((await outcome(again, "tree", { commit }))[0], 200);
    }
    const ended = createBitbucket(says(old), { api });
    assert.equal((await outcome(ended, "account"))[0], 401);

    await testProgram(api);
  });
  await testLists();
  await testAnswers();
}

/** Starts a program named twg in the way that people have it. */
async function testProgram(api: string) {
  const folder = await mkdtemp(join(tmpdir(), "qedo twg "));
  const { PATH, HOME } = process.env;
  try {
    if (process.platform === "win32")
      await writeFile(
        join(folder, "twg.cmd"),
        "@echo off\r\nset TWG_BBC_TOKEN=secret\r\nset TWG_BBC_USER=mira@acme.example\r\n%4 %5\r\n",
      );
    else {
      await writeFile(
        join(folder, "twg"),
        '#!/bin/sh\n[ "$1 $2 $3" = "env --exec --" ] || exit 1\nshift 3\nTWG_BBC_TOKEN=secret TWG_BBC_USER=mira@acme.example exec "$@"\n',
      );
      await chmod(join(folder, "twg"), 0o755);
    }
    process.env.PATH = folder + delimiter + (PATH ?? "");
    const signed = createApi(run, { bitbucket: api });
    const asked = { ref: "main" };
    assert.deepEqual(await outcome(signed, "bitbucket/commit", asked), [
      200,
      commit,
    ]);
    for (const question of [
      "",
      "commit",
      "gitlab/commit",
      "bitbucket/commit/x",
    ])
      assert.equal((await outcome(signed, question, asked))[0], 404);
    // A folder that depends on where Studio runs could hold any program.
    process.env.PATH = relative(process.cwd(), folder);
    if (process.platform !== "win32") {
      process.env.HOME = folder;
      assert.equal(await run("twg", []), "missing");
      // Where the installers put it, which not every terminal knows.
      await mkdir(join(folder, ".local", "bin"), { recursive: true });
      await rename(join(folder, "twg"), join(folder, ".local", "bin", "twg"));
      assert.equal(await run("twg", []), "failed");
    }
  } finally {
    process.env.PATH = PATH;
    if (HOME !== undefined) process.env.HOME = HOME;
    await rm(folder, { recursive: true });
  }
}

/** Lists that Bitbucket shortens, or that hold more than files. */
async function testLists() {
  const signed: Run = says(signedIn());
  const listed = async (answer: RequestListener) => {
    let found: unknown;
    let status: unknown;
    await withServer(answer, async (api) => {
      const bitbucket = createBitbucket(signed, { api });
      const [code, body] = await outcome(bitbucket, "tree", { commit });
      status = code;
      found = code === 200 ? JSON.parse(String(body)) : body;
    });
    return [status, found];
  };
  const values = [
    file("run", 1, "executable"),
    file("link", 1, "link"),
    file("module", 0, "subrepository"),
    file("large", 1, "lfs"),
    { path: "a/b", type: "commit_directory" },
  ];
  const entry = (path: string, mode: string, type: string, size: number) => ({
    path,
    mode,
    type,
    size,
  });
  const tree = [
    entry("run", "100644", "blob", 1),
    entry("link", "120000", "blob", 1),
    entry("module", "100644", "commit", 0),
    entry("large", "100644", "blob", 1),
  ];
  const depth = (request: { url?: string | undefined }) =>
    Number(
      new URL(request.url ?? "", "http://x").searchParams.get("max_depth"),
    );
  // Bitbucket gives up on what is too deep. The list then ends at a/b.
  for (const [most, truncated] of [
    [20, false],
    [6, false],
    [2, true],
  ] as const)
    assert.deepEqual(
      await listed((request, response) => {
        response
          .writeHead(depth(request) > most ? 555 : 200)
          .end(JSON.stringify({ values }));
      }),
      [200, { tree, truncated }],
    );
  const [status, message] = await listed((_, response) => {
    response.writeHead(555).end();
  });
  assert.equal(status, 502);
  assert.match(String(message), /too large/);

  // A list without an end is cut, and the next page is never elsewhere.
  // After a renaming, the pages that follow have the new name.
  const [renamed, both] = await listed((request, response) => {
    const url = request.url ?? "";
    const place = url.replace("/a/b/", "/a/new/");
    if (url.includes("/a/b/"))
      response.writeHead(301, { location: place }).end();
    else if (url.includes("&page=2"))
      response.end(JSON.stringify({ values: [file("y", 1)] }));
    else {
      // The address may look different, here without the last slash.
      const next =
        "http://" +
        String(request.headers.host) +
        url.replace("/?", "?") +
        "&page=2";
      response.end(JSON.stringify({ values: [file("x", 1)], next }));
    }
  });
  assert.equal(renamed, 200);
  assert.match(JSON.stringify(both), /"x".*"y"/);
  let pages = 0;
  const [, endless] = await listed((request, response) => {
    pages++;
    const next = "http://" + String(request.headers.host) + String(request.url);
    response.end(JSON.stringify({ values: [file("x", 1)], next }));
  });
  assert.equal(pages, 100);
  assert.match(JSON.stringify(endless), /"truncated":true\}$/);
  const list = "/repositories/a/b/src/" + commit + "/?x";
  for (const next of [
    "http://127.0.0.1:1" + list,
    "/user",
    "/other" + list,
    list.replace("/src/", "/diff/"),
    list.replace("/src/", "/src/../../../../user/"),
    "http://[",
  ]) {
    const [status, message] = await listed((_, response) => {
      response.end(JSON.stringify({ values: [], next }));
    });
    assert.equal(status, 502);
    assert.match(String(message), /does not understand/);
  }
}

async function testAnswers() {
  const signed: Run = says(signedIn());
  const cases: [number, Record<string, string>, string, number, RegExp][] = [
    [
      403,
      {},
      '{"error":{"message":"No."}}',
      403,
      /show this: No\. For a token.* run twg setup bitbucket --force/,
    ],
    [403, {}, "", 403, /show this\. For a token/],
    [429, {}, "", 429, /an hour\. Try again later\.$/],
    [500, {}, "", 502, /Bitbucket answered with error 500/],
    [200, {}, "<html>", 502, /does not understand/],
  ];
  for (const [sent, headers, body, status, text] of cases)
    await withServer(
      (_, response) => response.writeHead(sent, headers).end(body),
      async (api) => {
        const bitbucket = createBitbucket(signed, { api });
        for (const question of ["commit", "tree"]) {
          const asked = { ref: "main", commit };
          const [found, message] = await outcome(bitbucket, question, asked);
          assert.equal(found, status);
          assert.match(String(message), text);
        }
      },
    );
  // Another account may see more, or have requests left.
  for (const status of [401, 403, 404, 429])
    for (const question of ["commit", "tree", "file"])
      await withServer(
        (request, response) => {
          if (request.headers.authorization !== "Bearer secret")
            response.writeHead(status).end();
          else response.end(JSON.stringify({ values: [{ hash: commit }] }));
        },
        async (api) => {
          const twg = says(signedIn("old"), signedIn());
          const bitbucket = createBitbucket(twg, { api });
          const asked = { ref: "main", commit, path: "x" };
          const values = question === "tree" ? 502 : 200;
          assert.equal((await outcome(bitbucket, question, asked))[0], values);
          // Whoever signed out in the meantime hears that, not the refusal.
          const gone = createBitbucket(says(signedIn("old"), "failed"), {
            api,
          });
          const [found, message] = await outcome(gone, question, asked);
          assert.equal(found, 401);
          assert.match(String(message), /To open repositories on Bitbucket/);
        },
      );
  // A branch that is not there has nothing to do with the account.
  await withServer(
    (_, response) =>
      response.writeHead(404).end('{"error":{"data":{"shas":["x"]}}}'),
    async (api) => {
      let runs = 0;
      const bitbucket = createBitbucket(
        () => {
          runs++;
          return Promise.resolve(signedIn());
        },
        { api },
      );
      assert.equal((await outcome(bitbucket, "commit", { ref: "x" }))[0], 422);
      assert.equal(runs, 1);
    },
  );
  // Empty repositories have no main branch, or one without a commit.
  for (const main of [null, { name: "main" }])
    await withServer(
      (request, response) => {
        if (request.url?.includes("/commits"))
          response.writeHead(404).end('{"error":{"data":{"shas":["main"]}}}');
        else response.end(JSON.stringify({ mainbranch: main }));
      },
      async (api) => {
        const bitbucket = createBitbucket(signed, { api });
        assert.deepEqual(await outcome(bitbucket, "commit", { ref: "HEAD" }), [
          409,
          "This repository is empty.",
        ]);
      },
    );
  // The store of large files is elsewhere, and the token must not go there.
  const other: string[] = [];
  await withServer(
    (request, response) => {
      other.push(request.url ?? "");
      response.end();
    },
    async (elsewhere) => {
      await withServer(
        (_, response) => response.writeHead(301, { location: elsewhere }).end(),
        async (api) => {
          const bitbucket = createBitbucket(signed, { api });
          const asked = { commit, path: "x" };
          assert.deepEqual(await outcome(bitbucket, "file", asked), [415, ""]);
          const [status] = await outcome(bitbucket, "tree", asked);
          assert.equal(status, 502);
        },
      );
    },
  );
  assert.deepEqual(other, []);
  await withServer(
    (_, response) => response.end("x".repeat(largest + 1)),
    async (api) => {
      const bitbucket = createBitbucket(signed, { api });
      const [status] = await outcome(bitbucket, "file", { commit, path: "x" });
      assert.equal(status, 413);
    },
  );
}
