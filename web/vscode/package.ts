// Makes the package for one kind of computer, with the `qedo` command in it:
// node package.ts linux-x64 ../../target/release/qedo
import { createVSIX } from "@vscode/vsce";
import { chmodSync, cpSync, mkdirSync, rmSync } from "node:fs";

const [target, qedo] = process.argv.slice(2);
if (!target || !qedo) {
  throw new Error("usage: node package.ts <target> <path of qedo>");
}
rmSync("bin", { recursive: true, force: true });
mkdirSync("bin");
const command = target.startsWith("win32") ? "bin/qedo.exe" : "bin/qedo";
cpSync(qedo, command);
chmodSync(command, 0o755);
await createVSIX({
  target,
  // The bundle has everything that it needs.
  dependencies: false,
  packagePath: `qedo-${target}.vsix`,
});
