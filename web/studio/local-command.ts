// Asks the command lines that the person has signed in to.
import { execFile } from "node:child_process";
import { homedir } from "node:os";

/** `outdated` is a program that does not know the command yet. */
export type Result = { output: string } | "missing" | "outdated" | "failed";
export type Run = (program: string, args: string[]) => Promise<Result>;

/**
 * Has no time limit and is never stopped: the program may wait for the person,
 * or be about to save a sign-in that it has just renewed. What it says when it
 * fails is not kept, since it may hold a secret.
 */
export const run: Run = (program, args) =>
  new Promise((resolve) => {
    const child = execFile(
      program,
      args,
      {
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
            /^unknown (command|flag)/m.test(complaint) ? "outdated" : "failed",
          );
      },
    );
    child.stdin?.end();
  });
