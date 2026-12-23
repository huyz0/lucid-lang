// Stepping through runs with `qedo dap`.
import * as vscode from "vscode";
import type { QedoDocument } from "@qedo/types";
import { saveModels, timeLimit } from "./command.ts";

interface Step {
  id: number;
  text: string;
  changes: string[];
  error: string | null;
}

/** Where a run is, for the diagrams. */
export interface Run {
  document: QedoDocument;
  at: number;
}

export function start(
  program: vscode.Uri,
  options: { property?: string; walk?: boolean } = {},
): Thenable<boolean> {
  const folder = vscode.workspace.getWorkspaceFolder(program);
  return vscode.debug.startDebugging(folder, {
    type: "qedo",
    request: "launch",
    name: vscode.workspace.asRelativePath(program),
    program: program.fsPath,
    ...options,
  });
}

export function debugging(qedo: () => string): vscode.Disposable {
  const configurations: vscode.DebugConfigurationProvider = {
    async resolveDebugConfiguration(_, config) {
      // Nothing is set when somebody presses F5 without a launch.json.
      if (!config.type) {
        const document = vscode.window.activeTextEditor?.document;
        if (document?.languageId !== "qedo") return undefined;
        config.type = "qedo";
        config.request = "launch";
        config.name = "Check and step through";
        config["program"] = "${file}";
      }
      await saveModels();
      config["timeLimit"] ??= timeLimit();
      return config;
    },
  };
  return vscode.Disposable.from(
    vscode.debug.registerDebugConfigurationProvider("qedo", configurations),
    vscode.debug.registerDebugAdapterDescriptorFactory("qedo", {
      createDebugAdapterDescriptor: () =>
        new vscode.DebugAdapterExecutable(qedo(), ["dap"]),
    }),
  );
}

/** The run that is being debugged. */
export const session = () => {
  const session = vscode.debug.activeDebugSession;
  return session?.type === "qedo" ? session : undefined;
};

export async function view(from: vscode.DebugSession): Promise<Run> {
  const run = (await from.customRequest("qedo/view")) as {
    document: string;
    at: number;
  };
  return { document: JSON.parse(run.document) as QedoDocument, at: run.at };
}

/** Lets the person choose what happens next. */
export async function chooseStep(): Promise<void> {
  const from = session();
  if (!from) return;
  const { steps } = (await from.customRequest("qedo/steps")) as {
    steps: Step[];
  };
  if (steps.length === 0) {
    void vscode.window.showInformationMessage("No step is possible here.");
    return;
  }
  const items = steps.map((step) => ({
    label: step.text,
    detail: step.error ?? step.changes.join(", "),
    step: step.id,
  }));
  const choice = await vscode.window.showQuickPick(items, {
    title: "What happens next?",
    matchOnDetail: true,
  });
  if (choice) await from.customRequest("qedo/take", { step: choice.step });
}
