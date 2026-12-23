---
slug: /vscode
---

# Use VS Code

With the Qedo extension you can write a model, check it and step through a failure without a terminal. The checker is a part of the extension, and models never leave your computer.

## Install it

The extension is not in the Marketplace yet. You can make the package yourself with [Rust](https://rustup.rs) and [Node.js](https://nodejs.org) 24 or later:

```sh
git clone https://github.com/huyz0/qedo
cd qedo
cargo build --release -p qedo-checker
cd web/vscode
npm ci
npm run package -- linux-x64 ../../target/release/qedo
```

Instead of `linux-x64`, write `linux-arm64`, `darwin-arm64` (a Mac with an Apple chip), `darwin-x64` (a Mac with an Intel chip) or `win32-x64`. On Windows, the command is `qedo.exe`.

Then open the Command Palette in VS Code, choose **Extensions: Install from VSIX…** and pick the new `.vsix` file.

## Find a bug

1. Choose **Qedo: New Example Model** in the Command Palette, and then _Two transfers_.
2. Click the run button beside `expect "money is conserved"`. The rule fails, and you see the steps that break it.
3. Choose **Check and Step Through** at the top of the editor. Then step forwards and back, and look at the balances. Two transfers read the same balance, and the second one overwrites the work of the first.

## What it can do

| To do this                        | Use this                                                                                         |
| --------------------------------- | ------------------------------------------------------------------------------------------------ |
| Check all rules or one            | The run buttons beside the rules, or the **Testing** view                                        |
| Find steps that never happen      | **Run with Coverage** in the Testing view. Red lines are steps that never happened in the check. |
| Follow the run that breaks a rule | **Check and Step Through**, or **Debug Test** on the rule                                        |
| Take the run another way          | **Choose the Next Step** in the debug toolbar                                                    |
| Explore without a check           | **Qedo: Choose Every Step**                                                                      |
| See the model and its runs        | **Show Diagrams**. During debugging, the diagrams follow the run.                                |
| Let an AI agent check models      | Agents in VS Code find the [Qedo tools](ai.md#give-the-agent-tools) by themselves.               |

The editor also colours the text, shows mistakes while you type and lists the parts of a model in the Outline.

[Step through a run](debug.md) explains the debugger and its settings for `launch.json`. A check stops after a minute; the setting `qedo.timeLimit` changes that. Rules that it could not decide by then are errors, not passes.

A model can also limit its own check, for example with `max depth` or `explore only`. Then rules pass within these limits. The Testing view says so beside each rule, because that is not a proof.
