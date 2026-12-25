---
slug: /getting-started
---

# Get started

In a few minutes you will read a small model, find its bug and fix it. You can do all of it in the browser. Is this your first model ever? [Your first file](learn/first-file.mdx) starts even simpler.

## Read a model

One cookie is left, and two kids want it. Each kid looks into the jar first, and then takes the cookie:

```qedo title="last-cookie.qed"
model "The last cookie"

var cookies: -1..1 = 1

actor Kid count 2:
    var looked: bool = false
    var happy: bool = false

    action Look:
        when cookies > 0 and not looked
        looked = true

    action Take:
        when looked and not happy
        cookies -= 1
        happy = true

done when cookies <= 0

expect "nobody takes a cookie that isn't there": always cookies >= 0
expect "a kid can get the cookie": possible (some k in Kid: k.happy)
```

- `var` is something that changes. Each one has a type, which lists its possible values, and a first value.
- `actor Kid count 2` makes two kids. Each has its own `looked` and `happy`.
- `action` is one step. It can happen whenever its `when` line is true.
- `done when` says how the story may end.
- `expect` is a rule that you want to be true.

The model does not say in which order the actions happen. Qedo tries every order.

## Find the bug

Choose **Open in Studio** under the model. Studio checks it at once and reports that the first rule fails. Choose **Replay** beside the rule to step through the run that breaks it:

```text
✗ "nobody takes a cookie that isn't there" fails after 4 steps:
  0. initial state: cookies = 1, Kid[1].looked = false, Kid[1].happy = false, Kid[2].looked = false, Kid[2].happy = false
  1. Kid[1].Look: Kid[1].looked = true
  2. Kid[2].Look: Kid[2].looked = true
  3. Kid[1].Take: cookies = 0, Kid[1].happy = true
  4. Kid[2].Take: cookies = -1, Kid[2].happy = true
```

Both kids looked while the cookie was there. Then both took it. Real programs do the same with the last seat on a plane or the last ticket for a concert. For a rule like this one, Qedo always shows one of the shortest runs that break it.

## Fix it

Looking first is not enough. A kid must look **at the moment** it takes the cookie. Change `Take` in Studio:

```qedo
    action Take:
        when looked and cookies > 0
        cookies -= 1
        happy = true
```

Studio checks again as you type. Now both rules hold in every state that the model can reach. That covers every order of events, not a sample of them.

The rule with `possible` matters too. The first rule also holds if nobody ever gets a cookie. This one makes sure that somebody can.

## Use the command line

The `qedo` command does the same checks. It needs [Rust](https://rustup.rs) to build:

```sh
cargo install --git https://github.com/huyz0/qedo qedo-checker
qedo check last-cookie.qed
```

It exits with 0 when every rule holds and 1 when one fails. [Command line](command-line.md) lists the other results and commands.

AI coding agents can learn Qedo from a skill:

```sh
npx skills add huyz0/qedo
```

## Where to go next

- [Your first file](learn/first-file.mdx) starts from the very beginning, with a jar of cookies. Seven more lessons follow.
- [Examples](generated/examples.md) has complete models, from a lock to two-phase commit.
- [The language on one page](language.md) shows every part of a model, with links to all types, operators and statements.
- [Properties](generated/properties.md) shows how to say "always", "eventually" and "leads to".
- [Views and colours](generated/views.md) makes large state graphs easier to read in Studio.
- [Bind your code](connect/bind.mdx) connects a model to your program, and lets Qedo write tests for it.
- [Which problem do you have?](cases/which.md) shows mistakes that many programs make, such as charging a customer twice, and how to fix them.
- [Use Qedo with AI](ai.md) teaches your coding agent to write and check models.

Qedo is at version 0.0.1. The language and the command line may still change.
