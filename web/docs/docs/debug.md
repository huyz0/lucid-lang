---
slug: /debug
---

# Step through a run

When a rule fails, `qedo check` prints the run that breaks it. A debugger lets you walk along that run in your editor: one step at a time, forwards and back, with the line of each step and every value.

`qedo dap` is that debugger. It speaks the [Debug Adapter Protocol](https://microsoft.github.io/debug-adapter-protocol/), so it works in many editors.

## Set it up

In [Studio](https://huyz0.github.io/qedo/studio/) there is nothing to install: choose **Debug** beside a rule. The [Studio guide](generated/studio-guide.md#debug-a-run) explains it. The rest of this page is about other editors.

For VS Code, install [the extension](vscode.md). It has everything that you need.

For another editor, install the `qedo` command. It needs [Rust](https://rustup.rs):

```sh
cargo install --git https://github.com/huyz0/qedo qedo-checker
```

Then tell the editor to start `qedo dap`. For Neovim with [nvim-dap](https://github.com/mfussenegger/nvim-dap):

```lua
local dap = require("dap")
dap.adapters.qedo = { type = "executable", command = "qedo", args = { "dap" } }
dap.configurations.qedo = {
  { type = "qedo", request = "launch", name = "Check and step through", program = "${file}" },
}
vim.filetype.add({ extension = { qed = "qedo" } })
```

## What you can do

Starting the debugger checks the model. It prints the results and stops at the first state of a run that breaks a rule. If every rule holds, the run is yours: you choose each step.

| Command                       | What it does                                                                                  |
| ----------------------------- | --------------------------------------------------------------------------------------------- |
| Step over                     | Takes the next step of the run. Where the run ends, it takes the first possible step.         |
| Step back                     | Goes back one step.                                                                           |
| Step into, with a target      | Lists the steps that are possible here and takes the one you choose. The run goes on from it. |
| Continue and reverse continue | Goes to the next breakpoint, the next broken rule, or the end of the run.                     |
| Restart frame                 | Goes back to a step in the call stack. The stack is the run so far.                           |

A breakpoint on a line of an action, a message handler or a process stops the run after a step that has that line. What a model takes from another file with `use` has the line of the `use`.

You see the variables, actors, channels and rules at each step, and what the step changed. Hover over a name, or type an expression, to see its value. Write `Worker[1].x` for the variable `x` of an actor. The actor that took the step needs no name: write `x`.

## Settings

| Setting       | Meaning                                                                                                             |
| ------------- | ------------------------------------------------------------------------------------------------------------------- |
| `program`     | The `.qed` file.                                                                                                    |
| `property`    | The name of a rule. The debugger follows the run that breaks it, or the example of an `expect possible` rule.       |
| `constants`   | Values for constants that the model checks several of, such as `{"N": 3}`.                                          |
| `model`       | Which combination of constants, counted from 0 in the results of `qedo check --json`.                               |
| `result`      | Which result of that combination, counted from 0. It tells apart two rules with one name.                           |
| `walk`        | `true` skips the check and lets you choose every step.                                                              |
| `start`       | Which initial state your own walk begins in, counted from 0. It is 0 unless you say otherwise.                      |
| `stopOnEntry` | `false` runs to the first breakpoint or broken rule at once.                                                        |
| `timeLimit`   | How many seconds the check may take. It is 60 unless you say otherwise. A check that runs out of time is not proof. |
