import * as vscode from "vscode";
import { LanguageClient } from "vscode-languageclient/node";
import { checks } from "./checks.ts";
import { check, command, Models } from "./command.ts";
import { chooseStep, debugging, session, start } from "./debugging.ts";
import { Diagrams } from "./diagrams.ts";
import { newModel } from "./examples.ts";

export async function activate(context: vscode.ExtensionContext) {
  const qedo = () => command(context);
  /** Another `qedo` command was chosen. */
  const moved = new vscode.EventEmitter<void>();
  const models = new Models();
  const diagrams = new Diagrams(context.extensionUri);
  const tests = checks(qedo, (file, property) =>
    start(file, property === undefined ? {} : { property }),
  );

  const show = async () => {
    if (session()) return diagrams.follow();
    const document = await models.current();
    if (!document) return;
    const name = vscode.workspace.asRelativePath(document.uri);
    await vscode.window.withProgress(
      {
        location: vscode.ProgressLocation.Notification,
        title: `Checking ${name}`,
        cancellable: true,
      },
      async (progress, token) => {
        const result = await check(
          qedo(),
          document.fileName,
          token,
          (message) => {
            progress.report({ message });
          },
        );
        diagrams.show({ document: result }, `Qedo: ${name}`);
      },
    );
  };
  const debug = async (walk: boolean) => {
    const document = await models.current();
    if (document) await start(document.uri, walk ? { walk } : {});
  };
  /** Runs a command and says what went wrong. */
  const on = (name: string, action: (target?: vscode.Uri) => Promise<void>) =>
    vscode.commands.registerCommand(name, async (target?: vscode.Uri) => {
      try {
        await action(target);
      } catch (error) {
        if (error instanceof vscode.CancellationError) return;
        const text = error instanceof Error ? error.message : String(error);
        void vscode.window.showErrorMessage(text);
      }
    });

  context.subscriptions.push(
    models,
    diagrams,
    tests,
    debugging(qedo),
    on("qedo.newModel", (target) => newModel(context.extensionUri, target)),
    on("qedo.check", async () => {
      const document = await models.current();
      if (!document) return;
      await vscode.window.showTextDocument(document);
      await tests.check(document.uri);
    }),
    on("qedo.debug", () => debug(false)),
    on("qedo.walk", () => debug(true)),
    on("qedo.show", show),
    on("qedo.chooseStep", chooseStep),
    vscode.lm.registerMcpServerDefinitionProvider("qedo.mcp", {
      onDidChangeMcpServerDefinitions: moved.event,
      provideMcpServerDefinitions: () => {
        let path: string;
        try {
          path = qedo();
        } catch {
          // The person has seen what is wrong with the setting.
          return [];
        }
        const server = new vscode.McpStdioServerDefinition("Qedo", path, [
          "mcp",
        ]);
        const folder = vscode.workspace.workspaceFolders?.[0];
        if (folder) server.cwd = folder.uri;
        return [server];
      },
    }),
  );

  let client: LanguageClient | undefined;
  const restart = async () => {
    // One that did not start cannot be stopped either.
    await client?.dispose().catch(() => undefined);
    client = undefined;
    let path: string;
    try {
      path = qedo();
    } catch (error) {
      void vscode.window.showErrorMessage(String(error));
      return;
    }
    client = new LanguageClient(
      "qedo",
      "Qedo",
      { command: path, args: ["lsp"] },
      { documentSelector: [{ scheme: "file", language: "qedo" }] },
    );
    // Without it there are still checks and diagrams. The client says why.
    await client.start().catch(() => undefined);
  };
  // One after the other, or two of them could run.
  let restarts = Promise.resolve();
  const language = () => (restarts = restarts.then(restart));
  context.subscriptions.push(
    moved,
    { dispose: () => client?.dispose().catch(() => undefined) },
    vscode.workspace.onDidChangeConfiguration((change) => {
      if (!change.affectsConfiguration("qedo.path")) return;
      moved.fire();
      void language();
    }),
  );
  await language();
  await tests.ready;
  // For the tests of the extension.
  return { ...tests, diagrams };
}
