// Asks the command lines that the person has signed in to.
import { execFile } from "node:child_process";
import { accessSync, constants, statSync } from "node:fs";
import { homedir } from "node:os";
import { delimiter, isAbsolute, join } from "node:path";

/**
 * `outdated` is a program that does not know the command yet. gh complains
 * of an unknown flag, and twg of an unknown option.
 */
export type Result = { output: string } | "missing" | "outdated" | "failed";
export type Run = (program: string, args: string[]) => Promise<Result>;

const windows = process.platform === "win32";

/** Where installers put programs that not every terminal finds. */
const usual = (program: string) => [
  join(homedir(), ".local", "bin"),
  ...(process.env.LOCALAPPDATA
    ? [join(process.env.LOCALAPPDATA, "Programs", program, "bin")]
    : []),
];

/** The file of a program. On Windows npm installs programs as .cmd files. */
function locate(program: string) {
  if (isAbsolute(program)) return program;
  const folders = [
    ...(process.env.PATH ?? "").split(delimiter),
    ...usual(program),
  ];
  // A relative folder could hold anything.
  for (const folder of folders.filter((name) => isAbsolute(name)))
    for (const end of windows ? [".exe", ".cmd"] : [""]) {
      const file = join(folder, program + end);
      try {
        accessSync(file, constants.X_OK);
        if (statSync(file).isFile()) return file;
      } catch {
        // Not here.
      }
    }
  return null;
}

/** Only the command prompt can start a .cmd file. */
function throughPrompt(file: string, args: string[]) {
  const line = [file, ...args].map((part) => '"' + part + '"').join(" ");
  return {
    file: process.env.ComSpec ?? "cmd.exe",
    args: ["/d", "/s", "/c", '"' + line + '"'],
  };
}

/**
 * Has no time limit and is never stopped: the program may wait for the person,
 * or be about to save a sign-in that it has just renewed. What it says when it
 * fails is not kept, since it may hold a secret.
 * The arguments must be constants without quotes or %.
 */
export const run: Run = (program, args) =>
  new Promise((resolve) => {
    const file = locate(program);
    if (!file) {
      resolve("missing");
      return;
    }
    const prompt = windows && /\.cmd$/i.test(file);
    const start = prompt ? throughPrompt(file, args) : { file, args };
    const child = execFile(
      start.file,
      start.args,
      {
        windowsVerbatimArguments: prompt,
        // Windows also looks for programs in the folder where one starts.
        cwd: homedir(),
        env: {
          ...process.env,
          NoDefaultCurrentDirectoryInExePath: "1",
          GH_PROMPT_DISABLED: "1",
        },
        windowsHide: true,
      },
      (error, output, complaint) => {
        if (!error) resolve({ output });
        else if (error.code === "ENOENT") resolve("missing");
        else
          resolve(
            /^(error: )?unknown (command|flag|option)/m.test(complaint)
              ? "outdated"
              : "failed",
          );
      },
    );
    child.stdin?.end();
  });
