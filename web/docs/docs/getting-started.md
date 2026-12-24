---
slug: /getting-started
---

# Get started

In a few minutes you will read a small model, find its bug and fix it. You can do all of it in the browser. Is this your first model ever? [Your first file](learn/first-file.mdx) starts even simpler, with a jar of cookies.

## Read a model

A traffic light and a walk signal share a crossing:

```qedo title="road-crossing.qed"
model "Crossing"

type Colour = red | yellow | green

var light: Colour = red
var walking: bool = false

action Go:
    when light == red
    light = green

action Slow:
    when light == green
    light = yellow

action Stop:
    when light == yellow
    light = red

action StartWalking:
    when light == red and not walking
    walking = true

action FinishWalking:
    when walking
    walking = false

expect "cars and people never move together": never (light == green and walking)
expect "people can walk": possible walking
```

- `var` is something that changes. Each one has a type, which lists its possible values, and a first value.
- `action` is one step. It can happen whenever its `when` line is true.
- `expect` is a rule that you want to be true.

The model does not say in which order the actions happen. Qedo tries every order.

## Find the bug

Choose **Open in Studio** under the model. Studio checks it at once and reports that the first rule fails. Choose **Replay** beside the rule to step through the run that breaks it:

```text
✗ "cars and people never move together" fails after 2 steps:
  0. initial state: light = red, walking = false
  1. StartWalking: walking = true
  2. Go: light = green
```

Someone starts to walk on red, and then the light turns green while they are still on the road. For a rule like this one, Qedo always shows one of the shortest runs that break it.

## Fix it

The light must wait until nobody is walking. Change `Go` in Studio:

```qedo
action Go:
    when light == red and not walking
    light = green
```

Studio checks again as you type. Both rules now hold in all 4 states that the model can reach. That covers every order of events, not a sample of them.

`possible walking` matters too. Without it, a model where nobody ever walks would also pass.

## Use the command line

The `qedo` command does the same checks. It needs [Rust](https://rustup.rs) to build:

```sh
cargo install --git https://github.com/huyz0/qedo qedo-checker
qedo check road-crossing.qed
```

It exits with 0 when every rule holds and 1 when one fails. [Command line](command-line.md) lists the other results and commands.

AI coding agents can learn Qedo from a skill:

```sh
npx skills add huyz0/qedo
```

## Where to go next

- [Your first file](learn/first-file.mdx) starts from the very beginning, with a jar of cookies.
- [Examples](generated/examples.md) has complete models, from a lock to two-phase commit.
- [Language reference](generated/language.md) describes every type, operator and statement.
- [Properties](generated/properties.md) shows how to say "always", "eventually" and "leads to".
- [Views and colours](generated/views.md) makes large state graphs easier to read in Studio.
- [Bind your code](connect/bind.mdx) connects a model to your program, and lets Qedo write tests for it.
- [Use Qedo with AI](ai.md) teaches your coding agent to write and check models.

Qedo is at version 0.0.1. The language and the command line may still change.
