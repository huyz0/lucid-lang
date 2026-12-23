# Qedo for VS Code

[Qedo](https://huyz0.github.io/qedo/) is a language for describing how a system should behave. Its checker tries every order of steps and finds the ones that go wrong, before you write the code.

This extension has everything in it. You need no other program and no terminal.

## Start

1. Run **Qedo: New Example Model** from the Command Palette and choose _Two transfers_.
2. Click the run button beside a rule that begins with `expect`. The rule fails, and you see the steps that break it.
3. Click **Check and Step Through** at the top of the editor. Walk along those steps, forwards and back, and look at every value.

## What it does

- **Checks rules.** They are in the Testing view and have a run button beside them. _Run with Coverage_ marks the steps of the model that never happen. If a new file is missing there, press _Refresh Tests_: on Linux, VS Code does not notice every file.
- **Steps through runs.** Go forwards, back, or to a breakpoint. **Choose the Next Step** takes the run another way. **Choose Every Step** starts from nothing and lets you explore.
- **Draws diagrams.** **Show Diagrams** draws the model, its states and the messages between its parts. During debugging, the diagrams follow the run.
- **Helps you write.** It colours the text, shows mistakes while you type and lists the parts of a model in the Outline.
- **Helps AI agents.** Agents in VS Code can check models and explore runs with the Qedo tools.

The model never leaves your computer.

## Settings

| Setting          | Meaning                                                                            |
| ---------------- | ---------------------------------------------------------------------------------- |
| `qedo.timeLimit` | How many seconds a check may take. A check that runs out of time is not proof.     |
| `qedo.path`      | The absolute path of a `qedo` command to use instead of the one in this extension. |

Read [how to step through a run](https://huyz0.github.io/qedo/docs/debug) for the settings of the debugger.
