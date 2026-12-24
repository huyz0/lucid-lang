// Tests the local server without a build or packages: node local-test.ts
// With --site it also starts Studio as a user would, from the published page.
import assert from "node:assert/strict";
import { spawn } from "node:child_process";
import {
  mkdtemp,
  mkdir,
  readFile,
  readdir,
  rm,
  writeFile,
} from "node:fs/promises";
import { createServer, request, type RequestListener } from "node:http";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { Refusal, type Api } from "./local-api.ts";
import { testBitbucket } from "./local-bitbucket-test.ts";
import { testGitHub } from "./local-github-test.ts";
import { findPage } from "./local-page.ts";
import { knows, policyFor, serve } from "./local-server.ts";
import { protocol, site } from "./site.ts";

const html = (script: string) =>
  '<!doctype html><html lang="en"><title>Qedo Studio</title><script>' +
  script +
  "</script></html>\n";

interface Asked {
  method?: string;
  host?: string;
}
/** `fetch` does not allow another `Host`, so this asks by hand. */
function ask(url: string, { method = "GET", host }: Asked = {}) {
  return new Promise<{
    status: number | undefined;
    headers: NodeJS.Dict<string | string[]>;
    text: string;
  }>((resolve, reject) => {
    const sent = request(
      url,
      { method, ...(host ? { headers: { host } } : {}) },
      (response) => {
        let text = "";
        response.setEncoding("utf8");
        response.on("data", (part: string) => (text += part));
        response.on("end", () => {
          resolve({
            status: response.statusCode,
            headers: response.headers,
            text,
          });
        });
      },
    );
    sent.on("error", reject);
    sent.end();
  });
}

/** Answers with what it was asked, to show that a question arrived. */
const api: Api = (path, asked, signal) => {
  if (path === "refused") return Promise.reject(new Refusal(418, "Käse"));
  if (path === "broken") return Promise.reject(Error("secret"));
  if (path === "waits")
    return new Promise((_, reject) => {
      signal.addEventListener("abort", () => {
        left = true;
        reject(Error("secret"));
      });
      arrived();
    });
  return Promise.resolve({ status: 200, body: path + " " + asked.toString() });
};
let left = false;
let arrived = () => {};

async function testServer() {
  // SHA-256 of "a\nb", the script as a browser reads it.
  const hash = "fhj3NzEbLcOy8mndeDlrA1HxT7Zu+oefdoyyMYGIPHg=";
  const { server, address } = await serve(html("a\r\nb"), 0, api);
  try {
    const { origin, port, pathname } = new URL(address);
    assert.match(address, /^http:\/\/127\.0\.0\.1:\d+\/[\w-]{43}\/$/);
    const at = server.address();
    assert.ok(at && typeof at === "object" && at.address === "127.0.0.1");

    const page = await ask(address);
    assert.equal(page.status, 200);
    assert.equal(
      page.text,
      html("a\nb").replace("<html", '<html data-local="' + protocol + '"'),
    );
    const { date, connection, ...sent } = page.headers;
    assert.ok(date && connection);
    delete sent["keep-alive"];
    assert.deepEqual(sent, {
      "content-type": "text/html; charset=utf-8",
      "content-length": String(page.text.length),
      "content-security-policy":
        "default-src 'none'; script-src 'sha256-" +
        hash +
        "' 'wasm-unsafe-eval'; worker-src blob:; style-src 'unsafe-inline'; " +
        "img-src data:; font-src data:; " +
        "connect-src https://api.github.com https://raw.githubusercontent.com; " +
        "base-uri 'none'; form-action 'none'; frame-ancestors 'none'",
      "cache-control": "no-store",
      "cross-origin-resource-policy": "same-origin",
      "referrer-policy": "no-referrer",
      "x-content-type-options": "nosniff",
      "x-frame-options": "DENY",
    });

    const same = await ask(address, { host: "localhost:" + port });
    assert.equal(same.status, 200);
    const head = await ask(address, { method: "HEAD" });
    assert.deepEqual([head.status, head.text], [200, ""]);
    const bare = await ask(address.slice(0, -1));
    assert.deepEqual([bare.status, bare.headers.location], [308, pathname]);
    assert.equal((await ask(address + "?a=/b")).status, 200);

    // Nothing that lacks the key learns that Studio runs here, or the key.
    const key = pathname.slice(1, -1);
    const wrong = (key.startsWith("A") ? "B" : "A") + key.slice(1);
    for (const path of [
      "/",
      "//",
      "/" + wrong + "/",
      "/" + key.slice(1) + "/",
      "/" + key + "x/",
      "/x/" + key + "/",
      "/?" + key,
      "/favicon.ico",
    ]) {
      const { status, text, headers } = await ask(origin + path);
      assert.deepEqual([path, status, text], [path, 404, ""]);
      const names = Object.keys(headers).sort().join();
      assert.match(
        names,
        /^cache-control,connection,date,(keep-alive,)?transfer-encoding$/,
      );
    }
    for (const host of ["evil.test:" + port, "127.0.0.1", "localhost:1"])
      assert.equal((await ask(address, { host })).status, 404, host);
    for (const method of ["POST", "PUT", "DELETE", "OPTIONS"])
      assert.equal((await ask(address, { method })).status, 405, method);

    // Questions need the key as well, and their answers never run.
    const { status, text, headers } = await ask(address + "x/y?a=%2F?&b=1");
    assert.deepEqual([status, text], [200, "x/y a=%2F%3F&b=1"]);
    assert.equal(
      headers["content-security-policy"],
      "default-src 'none'; sandbox",
    );
    assert.equal(headers["content-type"], "text/plain; charset=utf-8");
    assert.equal(headers["x-content-type-options"], "nosniff");
    assert.equal(headers["x-qedo-studio"], protocol);
    assert.equal(headers["cache-control"], "no-store");
    assert.equal(headers["access-control-allow-origin"], undefined);
    assert.equal((await ask(origin + "/x/y")).status, 404);
    assert.equal((await ask(address + "x", { method: "POST" })).status, 405);
    assert.equal(
      (await ask(address + "x", { host: "evil.test:" + port })).status,
      404,
    );
    const refused = await ask(address + "refused");
    assert.deepEqual([refused.status, refused.text], [418, "Käse"]);
    const broken = await ask(address + "broken");
    assert.deepEqual(
      [broken.status, broken.text],
      [500, "Studio could not do this."],
    );
    // A page that is closed no longer waits for an answer.
    const waits = new Promise<void>((resolve) => (arrived = resolve));
    const leaving = request(address + "waits");
    leaving.on("error", () => undefined);
    leaving.end();
    await waits;
    leaving.destroy();
    for (let i = 0; !left && i < 100; i++)
      await new Promise((resolve) => setTimeout(resolve, 20));
    assert.ok(left);

    // Only a page that knows these questions is kept away from GitHub.
    const newer = html("").replace(
      "<title>",
      '<meta name="qedo-local" content="' + protocol + '" /><title>',
    );
    assert.match(policyFor(newer), /connect-src 'self';/);
    const index = await readFile(
      join(import.meta.dirname, "index.html"),
      "utf8",
    );
    assert.ok(knows(index));

    const second = await serve(html(""), 0, api);
    second.server.close();
    assert.notEqual(new URL(second.address).pathname, pathname);
    await assert.rejects(serve(html(""), Number(port), api), {
      code: "EADDRINUSE",
    });
  } finally {
    server.close();
  }
  assert.throws(() => policyFor("<html></html>"), /damaged/);
}

/** Runs `use` with a site that answers in the given way. */
async function withSite(
  answer: RequestListener,
  use: (url: string) => Promise<void>,
) {
  const server = createServer(answer);
  // As a proxy it refuses, as one does without the right password.
  server.on("connect", (_, socket) => {
    socket.on("error", () => undefined);
    socket.end("HTTP/1.1 407 Proxy Authentication Required\r\n\r\n");
  });
  await new Promise<void>((done) => server.listen(0, "127.0.0.1", done));
  const at = server.address();
  assert.ok(at && typeof at === "object");
  try {
    await use("http://127.0.0.1:" + at.port + "/");
  } finally {
    server.closeAllConnections();
    server.close();
  }
}

async function testPage() {
  const folder = await mkdtemp(join(tmpdir(), "qedo studio "));
  const saved = join(folder, ".page", "copy");
  const page = html("1");
  const sends =
    (text: string, status = 200): RequestListener =>
    (_, response) =>
      response.writeHead(status).end(text);
  const silent: RequestListener = () => undefined;
  const stalls: RequestListener = (_, response) =>
    response.write(page.slice(9));
  // The time without a copy, or with one, must not matter where the other counts.
  const [never, soon] = [600_000, 200];
  try {
    // Without a copy, each kind of failure says what is wrong.
    await withSite(sends("gone", 404), (url) =>
      assert.rejects(findPage(folder, url), /answered with error 404/),
    );
    for (const other of ["<title>Hotel</title></html>", page.slice(0, 60)])
      await withSite(sends(other), (url) =>
        assert.rejects(findPage(folder, url), /something else/),
      );
    for (const site of [silent, stalls])
      await withSite(site, (url) =>
        assert.rejects(
          findPage(folder, url, { first: soon, copy: never }),
          /Cannot download Studio.*It took too long/,
        ),
      );
    let closed = "";
    await withSite(sends(page), async (url) => {
      closed = url;
      const { text, from } = await findPage(folder, url);
      assert.equal(text, page);
      assert.ok(from.startsWith(url + " (of another version"), from);
    });
    assert.deepEqual(await readdir(join(folder, ".page")), ["copy"]);

    // A copy helps out, and a newer page replaces it.
    const offline = await findPage(folder, closed);
    assert.equal(offline.text, page);
    assert.match(offline.from, /copy of an earlier.*The connection failed: \w/);
    await withSite(sends("busy", 503), async (url) => {
      assert.match((await findPage(folder, url)).from, /copy.*error 503/);
    });
    for (const site of [silent, stalls])
      await withSite(site, async (url) => {
        const limits = { first: never, copy: soon };
        const { text, from } = await findPage(folder, url, limits);
        assert.equal(text, page);
        assert.match(from, /copy.*It took too long/);
      });
    // Slow is not silent: all of it takes longer than the limit.
    const newest = html("2").replace(
      "<title>",
      '<meta name="qedo-local" content="' + protocol + '" /><title>',
    );
    const slow: RequestListener = (_, response) => {
      const parts = newest.match(/[^]{1,12}/g) ?? [];
      const timer = setInterval(() => {
        const part = parts.shift();
        if (part !== undefined) response.write(part);
        else {
          clearInterval(timer);
          response.end();
        }
      }, 60);
    };
    await withSite(slow, async (url) => {
      const limits = { first: never, copy: 400 };
      const found = await findPage(folder, url, limits);
      assert.deepEqual(found, { text: newest, from: url });
    });

    // The same version is not sent again, and a newer one is.
    const asked: unknown[] = [];
    let version = "";
    const versions: RequestListener = (request, response) => {
      const known = request.headers["if-none-match"];
      asked.push(known);
      if (known === version) response.writeHead(304).end();
      else response.writeHead(200, { etag: version }).end(html(version));
    };
    await withSite(versions, async (url) => {
      const expect = async (next: string) => {
        version = next;
        assert.equal((await findPage(folder, url)).text, html(next));
        return asked.at(-1);
      };
      assert.equal(await expect('"v1"'), undefined);
      assert.equal(await expect('"v1"'), '"v1"');
      assert.equal(await expect('W/"v2"'), '"v1"');
      assert.equal(await expect('W/"v2"'), 'W/"v2"');
      // A damaged copy is not used, and does not stop the next download.
      const copy = await readFile(saved, "utf8");
      for (const damaged of [
        copy.slice(0, -20),
        copy.replace('W/"v2"', "\0\0\0"),
        "\0".repeat(copy.length),
        "",
      ]) {
        await writeFile(saved, damaged);
        assert.equal(await expect('W/"v2"'), undefined);
      }
    });

    // A copy that cannot be kept does not stop Studio, and leaves nothing.
    await rm(saved);
    await mkdir(join(saved, "x"), { recursive: true });
    await assert.rejects(findPage(folder, closed), /EISDIR|EACCES|EPERM/);
    await rm(join(folder, ".page"), { recursive: true });
    await writeFile(join(folder, ".page"), "");
    await withSite(sends(page), async (url) => {
      const { text, from } = await findPage(folder, url);
      assert.equal(text, page);
      assert.match(from, /No copy was kept\. \w/);
    });

    // Someone who builds Studio wants to see that build.
    await mkdir(join(folder, "dist"));
    await writeFile(join(folder, "dist", "index.html"), newest);
    assert.deepEqual(await findPage(folder, closed), {
      text: newest,
      from: "your build in dist",
    });
  } finally {
    await rm(folder, { recursive: true });
  }
}

/** Starts the program and answers with its first words, or how it ended. */
function run(args: string[], env: NodeJS.Dict<string> = {}) {
  const child = spawn(process.execPath, ["start.js", ...args], {
    cwd: import.meta.dirname,
    env: { ...process.env, ...env },
  });
  const ended = new Promise<string>((resolve, reject) => {
    let text = "";
    const add = (part: Buffer) => {
      text += part.toString();
      if (text.includes("Ctrl+C")) resolve(text);
    };
    child.stdout.on("data", add);
    child.stderr.on("data", add);
    child.on("error", reject);
    child.on("close", (code) => {
      resolve(text + "exit " + String(code));
    });
  });
  return { child, ended };
}

async function testProgram() {
  await withSite(
    () => undefined,
    async (url) => {
      const proxy = url.replace("//", "//me:secret@");
      const folder = await mkdtemp(join(tmpdir(), "qedo studio "));
      const code =
        'import http from "node:http";' +
        'import { findPage } from "./local-page.ts";' +
        "http.setGlobalProxyFromEnv();" +
        "await findPage(process.argv[1]).catch((e) => console.log(e.message));";
      const child = spawn(
        process.execPath,
        ["--input-type=module", "-e", code, folder],
        {
          cwd: import.meta.dirname,
          env: { ...process.env, HTTPS_PROXY: proxy, https_proxy: proxy },
        },
      );
      let text = "";
      child.stdout.on("data", (part: Buffer) => (text += part.toString()));
      await new Promise((done) => child.on("close", done));
      await rm(folder, { recursive: true });
      assert.match(
        text,
        /Cannot download.*password of the proxy in HTTPS_PROXY/,
      );
      assert.ok(!text.includes("secret"), text);
    },
  );
  const help = await run(["--help"]).ended;
  assert.match(help, /--no-open[^]*exit 0$/);
  for (const port of ["80", "65536", "1e3", "x"])
    assert.match(await run(["--port", port]).ended, /1024 to 65535\.\nexit 1$/);
  assert.match(await run(["--port", "6000"]).ended, /do not open port 6000/);
  for (const repos of [["gitlab.com/a/b"], ["a/b", "c/d"]])
    assert.match(await run(repos).ended, /Name one repository[^]*exit 1$/);
  assert.match(await run(["--prot", "1"]).ended, /--prot[^]*exit 1$/);
}

/** Needs the network. The page comes from the site, or from a build. */
async function testStart() {
  const first = run(["--no-open"]);
  try {
    const text = await first.ended;
    const address = /http:\/\/127\S+/.exec(text)?.[0];
    assert.ok(address, text);
    const page = await ask(address);
    assert.equal(page.status, 200);
    assert.ok(page.text.includes("<title>Qedo Studio</title>"));
    const { port } = new URL(address);
    assert.match(
      await run(["--no-open", "--port", port]).ended,
      /is not free[^]*exit 1$/,
    );
    // Settings that Node.js cannot use must not end in an error.
    const secret = "http://me:se%cret@proxy.example:8080";
    for (const proxy of ["proxy.example:8080", secret]) {
      const other = run(["--no-open"], {
        HTTPS_PROXY: proxy,
        https_proxy: proxy,
      });
      try {
        const text = await other.ended;
        assert.match(text, /goes without it/);
        assert.ok(!text.includes("cret"), text);
      } finally {
        other.child.kill();
      }
    }
    const direct = run(["--no-open", "a/b@x"]);
    try {
      assert.match(await direct.ended, /at http\S+\/#repo=a%2Fb%40x\n/);
    } finally {
      direct.child.kill();
    }
    // Without a wish for a port, a second Studio finds one.
    const second = run(["--no-open"]);
    try {
      assert.match(await second.ended, /Studio runs at http/);
    } finally {
      second.child.kill();
    }
  } finally {
    first.child.kill();
  }
}

assert.match(site, /^https:/);
await testServer();
await testGitHub();
await testBitbucket();
await testPage();
await testProgram();
if (process.argv.includes("--site")) await testStart();
