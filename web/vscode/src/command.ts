// The `qedo` command: where it is, and what a check of a model prints.
import { spawn } from "node:child_process";
import { dirname, isAbsolute } from "node:path";
import * as vscode from "vscode";
import type { QedoDocument } from "@qedo/types";

/** The command that the person chose, or the one in this extension. */
export function command(context: vscode.ExtensionContext): string {
  const chosen = settings().get("path", "").trim();
  if (chosen !== "") {
    // Some systems look for a bare name in the folder of the model first.
    if (isAbsolute(chosen)) return chosen;
    throw new Error(
      `The setting qedo.path must be an absolute path, not "${chosen}".`,
    );
  }
  const name = process.platform === "win32" ? "qedo.exe" : "qedo";
  return vscode.Uri.joinPath(context.extensionUri, "bin", name).fsPath;
}

export const settings = () => vscode.workspace.getConfiguration("qedo");

export const timeLimit = () => settings().get("timeLimit", 60);

/** The command reads files, and a model can use what others declare. */
export async function saveModels(): Promise<void> {
  for (const document of vscode.workspace.textDocuments) {
    if (document.languageId !== "qedo" || document.uri.scheme !== "file") {
      continue;
    }
    if (document.isDirty && !(await document.save())) {
      const name = vscode.workspace.asRelativePath(document.uri);
      throw new Error(`${name} could not be saved.`);
    }
  }
}

/** Checks a model. The document has the errors if the model has mistakes. */
export async function check(
  qedo: string,
  file: string,
  token: vscode.CancellationToken,
  progress: (line: string) => void,
): Promise<QedoDocument> {
  await saveModels();
  const options = ["--json", "--progress", "--time-limit", `${timeLimit()}s`];
  return new Promise((resolve, reject) => {
    const child = spawn(qedo, ["check", ...options, file], {
      cwd: dirname(file),
      stdio: ["ignore", "pipe", "pipe"],
    });
    const stop = token.onCancellationRequested(() => child.kill());
    let out = "";
    let said = "";
    child.stdout.setEncoding("utf8").on("data", (text: string) => {
      out += text;
    });
    child.stderr.setEncoding("utf8").on("data", (text: string) => {
      said = (said + text).slice(-4000);
      const line = text.trim().split("\n").at(-1);
      if (line) progress(line.trim());
    });
    child.on("error", (error) => {
      stop.dispose();
      reject(new Error(`Could not start ${qedo}: ${error.message}`));
    });
    child.on("close", () => {
      stop.dispose();
      if (token.isCancellationRequested) {
        reject(new vscode.CancellationError());
        return;
      }
      try {
        resolve(JSON.parse(out) as QedoDocument);
      } catch {
        reject(new Error(said.trim() || `${qedo} did not check the model`));
      }
    });
  });
}

/** Remembers which model was in front, for when something else is. */
export class Models implements vscode.Disposable {
  private last: vscode.TextDocument | undefined;
  private readonly listener = vscode.window.onDidChangeActiveTextEditor(
    (editor) => {
      this.see(editor);
    },
  );

  constructor() {
    this.see(vscode.window.activeTextEditor);
  }

  dispose(): void {
    this.listener.dispose();
  }

  private see(editor: vscode.TextEditor | undefined): void {
    if (editor?.document.languageId === "qedo") this.last = editor.document;
  }

  /** The model in front or before that, saved, or nothing if there is none. */
  async current(): Promise<vscode.TextDocument | undefined> {
    const front = vscode.window.activeTextEditor?.document;
    const candidates = [
      ...(front?.languageId === "qedo" ? [front] : []),
      ...(this.last?.isClosed === false ? [this.last] : []),
      ...vscode.workspace.textDocuments,
    ];
    const document = candidates.find(({ languageId }) => languageId === "qedo");
    if (!document) {
      const make = "New Example Model";
      const choice = await vscode.window.showInformationMessage(
        "Open a .qed file first.",
        make,
      );
      if (choice === make) {
        await vscode.commands.executeCommand("qedo.newModel");
      }
      return undefined;
    }
    if (document.isUntitled || document.isDirty) {
      const saved = await vscode.workspace.save(document.uri);
      return saved && (await vscode.workspace.openTextDocument(saved));
    }
    return document;
  }
}
