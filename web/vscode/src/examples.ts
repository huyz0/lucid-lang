// Models to start from.
import { homedir } from "node:os";
import * as vscode from "vscode";

const EXAMPLES = [
  {
    label: "Two transfers",
    detail: "Two transfers of money overwrite each other's work. It has a bug.",
    file: "transfer",
  },
  {
    label: "Road crossing",
    detail: "Cars and people share a road. It has a bug.",
    file: "crossing",
  },
  {
    label: "Request and reply",
    detail:
      "Clients ask a server over a network that loses messages. It has a bug.",
    file: "request_reply",
  },
  {
    label: "Lock",
    detail: "Workers take turns. Every rule holds.",
    file: "lock",
  },
];

/** Saves an example where the person says, and opens it. */
export async function newModel(
  extension: vscode.Uri,
  target?: vscode.Uri,
): Promise<void> {
  const choice = target
    ? EXAMPLES[0]
    : await vscode.window.showQuickPick(EXAMPLES, {
        title: "Which example do you want to start from?",
      });
  if (!choice) return;
  const name = `${choice.file}.qed`;
  const folder =
    vscode.workspace.workspaceFolders?.[0]?.uri ?? vscode.Uri.file(homedir());
  const place =
    target ??
    (await vscode.window.showSaveDialog({
      defaultUri: vscode.Uri.joinPath(folder, name),
      filters: { "Qedo models": ["qed"] },
      title: "Save the example",
    }));
  if (!place) return;
  const source = vscode.Uri.joinPath(extension, "dist", "examples", name);
  await vscode.workspace.fs.copy(source, place, { overwrite: true });
  await vscode.window.showTextDocument(place);
}
