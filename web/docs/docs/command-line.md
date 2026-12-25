---
slug: /command-line
---

# Command line

The `qedo` command checks models, proves them and compares them with real code. You will need only two or three of its commands most of the time.

New to Qedo? The lesson [Check and prove](learn/prove.mdx) shows the two main commands with a jar of cookies.

## Install

You need [Rust](https://rustup.rs):

```sh
cargo install --git https://github.com/huyz0/qedo qedo-checker
qedo --version
```

`qedo induct` and `qedo prove` also need [Z3](https://github.com/Z3Prover/z3), a program that solves logic problems. Install it in one of these ways:

```sh
brew install z3            # macOS
sudo apt install z3        # Debian and Ubuntu
pip install z3-solver      # anywhere with Python
```

If `z3 --version` prints a version, it is ready.

## Which command do I need?

| I want to…                                          | Use                                                     |
| --------------------------------------------------- | ------------------------------------------------------- |
| find bugs in a model                                | [`qedo check`](#find-bugs-qedo-check)                   |
| be sure for any number of workers, files or cookies | [`qedo induct`](#prove-every-size-qedo-induct)          |
| see whether my program follows the model            | [`qedo verify` and `qedo tests`](#check-real-code)      |
| prove that a method in my code follows the model    | [`qedo prove`](#check-real-code)                        |
| start from something that exists                    | [`qedo patterns` and `qedo library`](#ready-made-parts) |

## Find bugs: `qedo check`

```sh
qedo check cookie-jar.qed
```

It tries everything that can happen, at the sizes that the model names. For each rule it prints `✓`, or `✗` with the steps that break the rule. The model can do exactly what these steps say.

Give it several files to check them one after another. These options help when a check needs something else:

| When                           | Add                      | What it does                                                                           |
| ------------------------------ | ------------------------ | -------------------------------------------------------------------------------------- |
| it takes too long              | `--time-limit 10m`       | Stops looking for more after that time and reports what it found. Use `s`, `m` or `h`. |
| steps rarely affect each other | `--skip-orders`          | Does not try orders that make no difference.                                           |
| it runs out of memory          | `--disk states/`         | Keeps its work in a folder on the disk. Not on Windows.                                |
| the model is far too big       | `--simulate --runs 1000` | Follows random runs. This can find bugs, but it proves nothing.                        |
| a script reads the result      | `--json`                 | Prints JSON, for one file at a time.                                                   |

If a check is slow, first make the model smaller. Two or three workers are often enough to show a bug. [Checking models](checking.md) lists every option, explains the results and helps with common mistakes.

## Prove every size: `qedo induct`

```sh
qedo induct any-jar.qed
```

`check` covers the sizes that you name. `induct` looks for a proof that covers all of them. Name the sizes to vary in the `check:` block of the model, as in `Size in 1..4`; the proof then holds for every `Size`, not only for those four.

`induct` proves the rules of a model. To prove that a method in your code follows the model, use [`qedo prove`](#check-real-code).

Run `qedo check` first. Then read the answer of `induct` like this:

| It says       | It means                                                                                      | What to do                                                                   |
| ------------- | --------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| `PROVED`      | True for every size.                                                                          | Nothing. You are done with this rule.                                        |
| `NOT PROVED`  | It found a step that breaks the rule, from a state that may never occur.                      | If `check` passes, add a rule that says why that state cannot occur.         |
| `BROKEN`      | False from the start, or in a run that `--suggest` came to.                                   | Fix the model or the rule.                                                   |
| `UNKNOWN`     | No answer.                                                                                    | Give it more time with `--timeout-ms`, or larger examples with `--max-size`. |
| `not covered` | This kind of rule cannot be proved this way, for example one with `possible` or `eventually`. | Rely on `check`.                                                             |

The answer ends with a summary: what was checked, which rules it is not sure about, and which command to try next. “Not sure” does not mean that a rule is wrong.

[Proofs for every size](generated/induction.md) explains how it works and what it covers.

**A rule that is true but not proved** often needs another rule that says why some state cannot occur. `induct` can look for it:

```sh
qedo induct --suggest any-jar.qed
```

This can take up to 10 minutes. It prints the rules that it found and proved, ready to copy into your model. If it runs out of time or finds nothing, that says nothing against your rule. [Helper rules](generated/induction.md#helper-rules) has the details.

**Large numbers,** such as amounts of money, can be too much for `check`. Then try this:

```sh
qedo induct --steps 8 bank.qed
```

It is not a proof. It looks for a run of at most 8 steps that breaks a rule, without visiting the states one by one. [Runs that break a rule](generated/induction.md#runs-that-break-a-rule) has the details. It leaves out some rules, such as those with `possible`, `eventually` or `was`, and prints `not covered` beside each of them. It doesn’t look for deadlocks or errors in steps either.

Its exit codes differ from those below: 1 means that it found such a run, 3 that no run with so few steps breaks a rule that it covers, and 2 that it could not decide or that there is a mistake.

## Check real code

Each command links to the page that explains it.

| Command                                                               | What it does                                                                                  | For example                                              |
| --------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- | -------------------------------------------------------- |
| [`qedo verify`](connect/logs.mdx)                                     | Reads a log of what your program did, and checks that the model allows it.                    | `qedo verify jar.qed party.log`                          |
| [`qedo tests`](connect/generate-tests.mdx)                            | Writes test cases from the model, and can run them on your code in the same command.          | `qedo tests --negative jar.qed -o tests.json`            |
| [`qedo prove`](connect/prove.mdx)                                     | Proves that a method does what an action says. Needs Z3 or cvc5.                              | `qedo prove jar.qed --lower --action Kid.take`           |
| [`qedo service`](generated/attached-models.md#external-http-services) | Sends test requests to an HTTP service. It resets the data there, so use only a test service. | `qedo service bank.qed --base-url http://localhost:8080` |

These commands help you connect a model to code:

| Command                                                                                                    | What it does                                                                                                 | For example                                                                                      |
| ---------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------ |
| [`qedo attach`](generated/attached-models.md)                                                              | Writes a file that says which method belongs to which action, for a model without annotations.               | `qedo attach jar.qed --to jar.go -o jar.attach.yaml`                                             |
| [`qedo bind`](connect/bind.mdx)                                                                            | Writes the adapter that runs generated tests against your code.                                              | `qedo bind jar.qed -o binding_test.go`                                                           |
| [`qedo instrument`](generated/attached-models.md#runtime-instrumentation)                                  | Adds the log lines that `verify` reads.                                                                      | `qedo instrument bank.qed --impl Bank --action Teller.transfer --actor-id teller -o Staged.java` |
| [`qedo extract`](generated/implementation-bindings.md#using-a-contract)                                    | Prints the model that is written in the comments of a source file.                                           | `qedo extract src -o bank.qed`                                                                   |
| [`qedo models`](generated/implementation-bindings.md#phase-18--model-discovery-and-filtering)              | Lists the models in a file or folder.                                                                        | `qedo models src`                                                                                |
| [`qedo locations`](generated/native-annotations.md#finding-local-sources)                                  | Lists the source files that a model names.                                                                   | `qedo locations jar.qed`                                                                         |
| [`qedo bindings --resolve`](generated/native-annotations.md#inspecting-local-bindings)                     | Shows which method each action is connected to.                                                              | `qedo bindings jar.qed --resolve`                                                                |
| [`qedo resolve`](generated/implementation-bindings.md#phase-10--compiler-backed-implementation-resolution) | Asks the compiler of the project which method an action belongs to, for a model in the comments of the code. | `qedo resolve src --impl Bank --action Teller.transfer`                                          |
| [`qedo schedules`](generated/implementation-bindings.md#generating-and-running-schedules)                  | Lists orders in which a test can run two or more calls.                                                      | `qedo schedules jar.qed --action Kid.take`                                                       |

## Ready-made parts

| Command                                  | What it does                                                                     |
| ---------------------------------------- | -------------------------------------------------------------------------------- |
| [`qedo patterns`](generated/patterns.md) | Lists models of common designs, such as a lock. `qedo patterns lock` prints one. |
| [`qedo library`](generated/library.md)   | Lists definitions to use in your model. `qedo library graphs` prints one.        |

## Other tools

| Command                                                       | What it does                                              | For example                           |
| ------------------------------------------------------------- | --------------------------------------------------------- | ------------------------------------- |
| [`qedo export --tla`](generated/tla-export.md)                | Writes the model for TLC, the checker of TLA+.            | `qedo export --tla jar.qed --out tla` |
| [`qedo lsp`](generated/native-annotations.md#language-server) | Shows mistakes in your editor. The editor starts it.      | none: another program starts it       |
| [`qedo dap`](debug.md)                                        | Steps through a run in your editor. The editor starts it. | none: another program starts it       |
| [`qedo mcp`](ai.md#give-the-agent-tools)                      | Lets an AI agent use Qedo. The agent starts it.           | none: another program starts it       |

## Exit codes

A script can tell from the exit code how it went:

| Code | `qedo check`                                                                                    | `qedo induct`                                                           |
| ---- | ----------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| 0    | Every rule holds.                                                                               | Every rule that it covers is proved.                                    |
| 1    | A rule fails, or the model cannot start, for example because a first value is outside its type. | A rule is false from the start, or `--suggest` finds it false in a run. |
| 2    | There is a mistake in the model or the command.                                                 | Something is not proved, or there is a mistake.                         |
| 3    | Nothing failed, but the check did not finish. Not a proof.                                      |                                                                         |

A `0` from `check` is not a proof if the result says `Incomplete`, for example with `--max-depth` or `--simulate`. Run `qedo --help` to see every command with all its options.
