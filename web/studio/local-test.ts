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
import { findPage, site } from "./local-page.ts";
import { policyFor, serve } from "./local-server.ts";

const html = (script: string) =>
  "<!doctype html><title>Qedo Studio</title><script>" +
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

async function testServer() {
  // SHA-256 of "a\nb", the script as a browser reads it.
  const hash = "fhj3NzEbLcOy8mndeDlrA1HxT7Zu+oefdoyyMYGIPHg=";
  const { server, address } = await serve(html("a\r\nb"), 0);
  try {
    const { origin, port, pathname } = new URL(address);
    assert.match(address, /^http:\/\/127\.0\.0\.1:\d+\/[\w-]{43}\/$/);
    const at = server.address();
    assert.ok(at && typeof at === "object" && at.address === "127.0.0.1");

    const page = await ask(address);
    assert.equal(page.status, 200);
    assert.equal(page.text, html("a\nb"));
    const policy = String(page.headers["content-security-policy"]);
    assert.ok(policy.includes("'sha256-" + hash + "'"), policy);
    assert.ok(!/script-src[^;]*'unsafe-(inline|eval)'/.test(policy));
    assert.equal(page.headers["access-control-allow-origin"], undefined);
    assert.equal(page.headers["referrer-policy"], "no-referrer");
    assert.equal(page.headers["cache-control"], "no-store");
    assert.equal(page.headers["x-frame-options"], "DENY");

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
      "/" + key + "/other",
      "/" + key + "//",
    ]) {
      const { status, text, headers } = await ask(origin + path);
      assert.deepEqual([path, status, text], [path, 404, ""]);
      assert.equal(headers.location, undefined);
    }
    for (const host of ["evil.test:" + port, "127.0.0.1", "localhost:1"])
      assert.equal((await ask(address, { host })).status, 404, host);
    for (const method of ["POST", "PUT", "DELETE", "OPTIONS"])
      assert.equal((await ask(address, { method })).status, 405, method);

    const second = await serve(html(""), 0);
    second.server.close();
    assert.notEqual(new URL(second.address).pathname, pathname);
    await assert.rejects(serve(html(""), Number(port)), { code: "EADDRINUSE" });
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
  const page = html("1");
  const sends =
    (text: string, status = 200): RequestListener =>
    (_, response) =>
      response.writeHead(status).end(text);
  try {
    // Without a copy, each kind of failure says what is wrong.
    await withSite(sends("gone", 404), (url) =>
      assert.rejects(findPage(folder, url), /answered with error 404/),
    );
    for (const other of ["<title>Hotel</title></html>", page.slice(0, 60)])
      await withSite(sends(other), (url) =>
        assert.rejects(findPage(folder, url), /something else/),
      );
    let closed = "";
    await withSite(sends(page), async (url) => {
      closed = url;
      assert.deepEqual(await findPage(folder, url), { text: page, from: url });
    });
    assert.deepEqual(await readdir(join(folder, ".page")), ["index.html"]);

    // A copy helps out, and a newer page replaces it.
    const offline = await findPage(folder, closed);
    assert.equal(offline.text, page);
    assert.match(offline.from, /copy of your last start\. The connection/);
    await withSite(sends("busy", 503), async (url) => {
      assert.match((await findPage(folder, url)).from, /copy.*error 503/);
    });
    await withSite(sends(html("2")), async (url) => {
      assert.equal((await findPage(folder, url)).text, html("2"));
    });
    const saved = join(folder, ".page", "index.html");
    assert.equal(await readFile(saved, "utf8"), html("2"));
    await writeFile(saved, page.slice(0, 60));
    await assert.rejects(findPage(folder, closed), /Cannot download Studio/);

    // Someone who builds Studio wants to see that build.
    await mkdir(join(folder, "dist"));
    await writeFile(join(folder, "dist", "index.html"), html("mine"));
    assert.equal((await findPage(folder, closed)).text, html("mine"));
  } finally {
    await rm(folder, { recursive: true });
  }
}

/** Starts the program and answers with its first words, or how it ended. */
function run(...args: string[]) {
  const child = spawn(process.execPath, ["local.ts", ...args], {
    cwd: import.meta.dirname,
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
  const help = await run("--help").ended;
  assert.match(help, /--no-open[^]*exit 0$/);
  for (const port of ["0", "65536", "1e3", "x"])
    assert.match(await run("--port", port).ended, /1 to 65535\.\nexit 1$/);
  assert.match(await run("--prot", "1").ended, /--prot[^]*exit 1$/);
}

/** Needs the network. The page comes from the site, or from a build. */
async function testStart() {
  const first = run("--no-open");
  try {
    const text = await first.ended;
    const address = /http:\/\/127\S+/.exec(text)?.[0];
    assert.ok(address, text);
    const page = await ask(address);
    assert.equal(page.status, 200);
    assert.ok(page.text.includes("<title>Qedo Studio</title>"));
    const { port } = new URL(address);
    assert.match(
      await run("--no-open", "--port", port).ended,
      /is not free[^]*exit 1$/,
    );
    // Without a wish for a port, a second Studio finds one.
    const second = run("--no-open");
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
await testPage();
await testProgram();
if (process.argv.includes("--site")) await testStart();
