// The page with the diagrams of a model. While a run is debugged, it follows
// the run.
import { randomBytes } from "node:crypto";
import * as vscode from "vscode";
import type { QedoDocument } from "@qedo/types";
import { session, view } from "./debugging.ts";

export interface Shown {
  document: QedoDocument;
  /** The step to show, if a debugger says so. */
  step?: number;
}

/** What the page says after it draws. It says "ready" before. */
export interface Drawn {
  step?: number;
  pictures: number;
}

export class Diagrams implements vscode.Disposable {
  private panel: vscode.WebviewPanel | undefined;
  private shown: Shown | undefined;
  /** What the page drew last. */
  drawn: Drawn | undefined;
  private readonly tracker: vscode.Disposable;

  constructor(private readonly extension: vscode.Uri) {
    this.tracker = vscode.debug.registerDebugAdapterTrackerFactory("qedo", {
      createDebugAdapterTracker: (from) => ({
        onDidSendMessage: (message: { event?: string }) => {
          // An open page follows each run.
          if (message.event === "stopped" && this.panel) {
            void this.follow(from, false);
          }
        },
        onWillStopSession: () => {
          // The run that the page waits for does not come.
          if (this.panel && !this.shown) this.panel.dispose();
        },
      }),
    });
  }

  dispose(): void {
    this.tracker.dispose();
    this.panel?.dispose();
  }

  /** Shows the run that is being debugged, now and after each step. */
  async follow(from = session(), asked = true): Promise<void> {
    if (!from) return;
    const run = await view(from).catch(() => undefined);
    if (run) {
      const shown = { document: run.document, step: run.at };
      this.show(shown, "Qedo: this run", asked);
    } else if (asked) {
      // The check still runs. A new page fills when the run starts.
      this.shown = undefined;
      this.panel?.dispose();
      this.panel = this.open();
    }
  }

  show(shown: Shown, title: string, asked = true): void {
    this.shown = shown;
    this.panel ??= this.open();
    this.panel.title = title;
    if (asked) this.panel.reveal(undefined, true);
    this.send();
  }

  private send(): void {
    if (this.shown) void this.panel?.webview.postMessage(this.shown);
  }

  private open(): vscode.WebviewPanel {
    const root = vscode.Uri.joinPath(this.extension, "dist");
    const panel = vscode.window.createWebviewPanel(
      "qedo.diagrams",
      "Qedo",
      { viewColumn: vscode.ViewColumn.Beside, preserveFocus: true },
      {
        enableScripts: true,
        localResourceRoots: [root],
        retainContextWhenHidden: true,
      },
    );
    const script = panel.webview.asWebviewUri(
      vscode.Uri.joinPath(root, "page.js"),
    );
    const nonce = randomBytes(16).toString("hex");
    const policy = `default-src 'none'; style-src 'unsafe-inline'; script-src 'nonce-${nonce}'`;
    panel.webview.html = `<!doctype html>
<html lang="en">
  <head>
    <meta charset="utf-8" />
    <meta http-equiv="Content-Security-Policy" content="${policy}" />
    <title>Qedo</title>
    <style>
      body { background: #fff; color: #222; padding: 12px; }
      /* A run that is debugged is the only result. */
      .run aside { display: none; }
      @media (max-width: 800px) {
        div:has(> aside) { flex-direction: column; }
        aside, main { width: 100% !important; }
      }
    </style>
  </head>
  <body>
    <div id="root">Checking the model…</div>
    <script nonce="${nonce}" src="${script.toString()}"></script>
  </body>
</html>`;
    panel.webview.onDidReceiveMessage((message: "ready" | Drawn) => {
      if (message === "ready") this.send();
      else this.drawn = message;
    });
    panel.onDidDispose(() => {
      if (this.panel === panel) this.panel = undefined;
    });
    return panel;
  }
}
