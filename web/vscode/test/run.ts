// Installs a package of the extension in a fresh VS Code, as a person would,
// and runs the tests there: node test/run.ts qedo-linux-x64.vsix
import {
  downloadAndUnzipVSCode,
  resolveCliArgsFromVSCodeExecutablePath,
  runTests,
} from "@vscode/test-electron";
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const [vsix] = process.argv.slice(2);
if (!vsix) throw new Error("usage: node test/run.ts <file.vsix>");
const root = resolve(import.meta.dirname, "..");

// Short, because the path of a socket in it has a limit.
const temporary = mkdtempSync(join(tmpdir(), "qedo-"));
const models = join(temporary, "models");
cpSync(join(root, "dist/examples"), models, { recursive: true });
const places = [
  `--user-data-dir=${join(temporary, "user")}`,
  `--extensions-dir=${join(temporary, "extensions")}`,
];

const version = process.env["VSCODE_VERSION"] ?? "stable";
const vscodeExecutablePath = await downloadAndUnzipVSCode(version);
const [cli, ...options] = resolveCliArgsFromVSCodeExecutablePath(
  vscodeExecutablePath,
  { reuseMachineInstall: true },
);
if (!cli) throw new Error("VS Code has no command line");
const sandbox = process.platform === "linux" ? ["--no-sandbox"] : [];
const install = ["--install-extension", resolve(vsix)];
const installed = spawnSync(
  cli,
  [...options, ...sandbox, ...places, ...install],
  {
    stdio: "inherit",
    shell: process.platform === "win32",
  },
);
if (installed.status !== 0) throw new Error("could not install the package");

// The tests need an extension under development. It does nothing.
const runner = join(temporary, "runner");
mkdirSync(runner);
const empty = { name: "runner", publisher: "qedo", version: "0.0.1" };
const manifest = { ...empty, engines: { vscode: "*" } };
writeFileSync(join(runner, "package.json"), JSON.stringify(manifest));

await runTests({
  vscodeExecutablePath,
  extensionDevelopmentPath: runner,
  extensionTestsPath: join(root, "dist/test/suite.cjs"),
  launchArgs: [
    models,
    ...places,
    ...sandbox,
    "--disable-workspace-trust",
    "--skip-welcome",
    "--skip-release-notes",
  ],
});
