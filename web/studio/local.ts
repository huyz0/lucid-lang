// Runs Studio on this computer: npm start
import { spawn } from "node:child_process";
import http from "node:http";
import tls from "node:tls";
import { parseArgs } from "node:util";
import { findPage } from "./local-page.ts";
import { serve, type Local } from "./local-server.ts";

const usage = `Runs Qedo Studio on this computer.

  npm start -- [options]

  --port <number>  use this port instead of 7333
  --no-open        do not open the browser
  --help           show this text`;
const usual = 7333;

/** The program that opens an address in the usual browser. */
function opener(address: string): [string, string[]] {
  switch (process.platform) {
    case "win32":
      return ["rundll32", ["url.dll,FileProtocolHandler", address]];
    case "darwin":
      return ["open", [address]];
    default:
      return ["xdg-open", [address]];
  }
}

/** Browsers refuse these, since other services use them. */
const refused = new Set([
  1719, 1720, 1723, 2049, 3659, 4045, 4190, 5060, 5061, 6000, 6566, 6665, 6666,
  6667, 6668, 6669, 6679, 6697, 10080,
]);
/** Browsers leave out port 80, and systems keep the lowest ones. */
function readPort(text: string) {
  const port = Number(text);
  if (!/^\d+$/.test(text) || port < 1024 || port > 65535)
    throw Error("--port needs a number from 1024 to 65535.");
  if (refused.has(port))
    throw Error("Browsers do not open port " + port + ". Choose another one.");
  return port;
}

/** Company networks often have a proxy and certificates of their own. */
function useNetworkSettings() {
  tls.setDefaultCACertificates([
    ...tls.getCACertificates("default"),
    ...tls.getCACertificates("system"),
  ]);
  try {
    http.setGlobalProxyFromEnv();
  } catch {
    // The reason could show the password of the proxy.
    console.log(
      "Studio cannot use the proxy that HTTP_PROXY or HTTPS_PROXY names, and goes without it. It should look like http://proxy.example:8080.",
    );
  }
}

async function start(page: string, port: number | undefined): Promise<Local> {
  try {
    return await serve(page, port ?? usual);
  } catch (error) {
    // Windows reserves some ports and then refuses access to them.
    const taken =
      error instanceof Error &&
      "code" in error &&
      (error.code === "EADDRINUSE" || error.code === "EACCES");
    if (!taken) throw error;
    if (port !== undefined)
      throw Error("Port " + port + " is not free. Choose another one.", {
        cause: error,
      });
    return serve(page, 0);
  }
}

async function main() {
  const [major = 0, minor = 0] = process.versions.node.split(".").map(Number);
  if (major < 24 || (major === 24 && minor < 14))
    throw Error(
      "Studio needs Node.js 24.14 or later. This is " + process.version + ".",
    );
  const { values } = parseArgs({
    options: {
      port: { type: "string" },
      "no-open": { type: "boolean" },
      help: { type: "boolean" },
    },
  });
  if (values.help) {
    console.log(usage);
    return;
  }
  const port = values.port === undefined ? undefined : readPort(values.port);
  useNetworkSettings();
  console.log("Looking for the newest Studio…");
  const page = await findPage(import.meta.dirname);
  const { address } = await start(page.text, port);
  console.log("Page: " + page.from);
  console.log("Studio runs at " + address);
  console.log("Press Ctrl+C to stop it.");
  if (values["no-open"]) return;
  const [program, args] = opener(address);
  const child = spawn(program, args, { stdio: "ignore", detached: true });
  child.on("error", () => {
    console.log("Open the address above in your browser.");
  });
  child.unref();
}

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : error);
  process.exitCode = 1;
});
