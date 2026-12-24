// Serves Studio to the browser of the person who started it, and to nobody else.
import { createHash, randomBytes, timingSafeEqual } from "node:crypto";
import {
  createServer,
  type IncomingMessage,
  type Server,
  type ServerResponse,
} from "node:http";
import { Refusal, type Api } from "./local-api.ts";
import { protocol } from "./site.ts";

/** Where a page sends requests that does not know this server's questions. */
const reads = "https://api.github.com https://raw.githubusercontent.com";

export const knows = (page: string) =>
  page.includes('<meta name="qedo-local" content="' + protocol + '" />');

const digest = (text: string) => createHash("sha256").update(text).digest();

/** Lets the page run its own script and checker, and nothing from elsewhere. */
export function policyFor(page: string) {
  const start = page.indexOf("<script>");
  const end = page.lastIndexOf("</script>");
  if (start < 0 || end < start) throw Error("The page of Studio is damaged.");
  const script = page.slice(start + "<script>".length, end);
  return [
    "default-src 'none'",
    "script-src 'sha256-" +
      digest(script).toString("base64") +
      "' 'wasm-unsafe-eval'",
    "worker-src blob:",
    "style-src 'unsafe-inline'",
    "img-src data:",
    "font-src data:",
    "connect-src " + (knows(page) ? "'self'" : reads),
    "base-uri 'none'",
    "form-action 'none'",
    "frame-ancestors 'none'",
  ].join("; ");
}

export interface Local {
  server: Server;
  /** Contains the key, so only the person who started Studio should see it. */
  address: string;
}

/**
 * Other programs and web sites can reach a local port as well. They would need
 * the key, which is new each time and is the first part of every address.
 */
export async function serve(
  page: string,
  port: number,
  api: Api,
): Promise<Local> {
  // A browser reads line ends as \n before it compares the script.
  const text = page
    .replace(/\r\n?/g, "\n")
    // Tells the page that its address is of no use to others.
    .replace("<html ", '<html data-local="' + protocol + '" ');
  const body = Buffer.from(text);
  const headers = {
    "content-security-policy": policyFor(text),
    "cache-control": "no-store",
    "cross-origin-resource-policy": "same-origin",
    "referrer-policy": "no-referrer",
    "x-content-type-options": "nosniff",
    "x-frame-options": "DENY",
  };
  const key = randomBytes(32).toString("base64url");
  const expected = digest(key);
  let hosts: string[] = [];

  function answer(request: IncomingMessage, response: ServerResponse) {
    const [path = "", ...query] = (request.url ?? "").split("?");
    const [, given = "", ...rest] = path.split("/");
    // A site can point its own name at this computer. `Host` still shows it.
    const known =
      hosts.includes(request.headers.host ?? "") &&
      timingSafeEqual(digest(given), expected);
    const question = rest.join("/");
    if (!known) {
      // Not even the policy, which would tell that Studio runs here.
      response.writeHead(404, { "cache-control": "no-store" }).end();
      return;
    }
    // The key without a slash would be the base of no relative address.
    if (!rest.length) {
      response.writeHead(308, { ...headers, location: "/" + key + "/" }).end();
      return;
    }
    if (request.method !== "GET" && request.method !== "HEAD") {
      response.writeHead(405, { ...headers, allow: "GET, HEAD" }).end();
      return;
    }
    if (question) {
      void reply(question, new URLSearchParams(query.join("?")), response);
      return;
    }
    response.writeHead(200, {
      ...headers,
      "content-type": "text/html; charset=utf-8",
      "content-length": body.byteLength,
    });
    response.end(request.method === "HEAD" ? undefined : body);
  }

  async function reply(
    question: string,
    asked: URLSearchParams,
    response: ServerResponse,
  ) {
    const gone = new AbortController();
    response.on("close", () => {
      gone.abort();
    });
    const { status, body } = await api(question, asked, gone.signal).catch(
      (error: unknown) =>
        error instanceof Refusal
          ? { status: error.status, body: error.message }
          : { status: 500, body: "Studio could not do this." },
    );
    response.writeHead(status, {
      ...headers,
      // Whatever a file holds, a browser that opens it here runs none of it.
      "content-security-policy": "default-src 'none'; sandbox",
      "content-type": "text/plain; charset=utf-8",
      // Another Studio may run here by now, which does not know the old key.
      "x-qedo-studio": protocol,
      "content-length": Buffer.byteLength(body),
    });
    response.end(body);
  }

  const server = createServer(answer);
  await new Promise<void>((resolve, reject) => {
    server.once("error", reject);
    server.listen(port, "127.0.0.1", () => {
      server.off("error", reject);
      resolve();
    });
  });
  const at = server.address();
  if (!at || typeof at === "string") throw Error("No port was opened.");
  hosts = ["127.0.0.1:" + at.port, "localhost:" + at.port];
  return { server, address: "http://127.0.0.1:" + at.port + "/" + key + "/" };
}
