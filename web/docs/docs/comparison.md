---
slug: /comparison
---

# Qedo, TLA+ and Rattle

[TLA+](https://github.com/tlaplus/tlaplus) and Qedo do the same job: they check the design of a system. [Rattle](https://github.com/anthropics/rattle), from Anthropic, does a different one: it is a programming language whose compiler checks proofs about the program. So Qedo and TLA+ are a fair comparison, and Rattle is here to show where each kind of tool fits.

This page describes the tools as they were in December 2026.

## Which one to use

- **Choose Qedo** to find mistakes in a design with several things happening at once, and to check that existing Java, Kotlin, Go, Rust or TypeScript code follows it.
- **Choose TLA+** if you need a mature tool with a long record in industry, or mathematics that Qedo does not have.
- **Look at Rattle** if you want to write new code together with a proof of what it does, and can accept a research preview.

## At a glance

|                                | Qedo                                                                                                 | TLA+                                                             | Rattle                                                          |
| ------------------------------ | ---------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------- | --------------------------------------------------------------- |
| What you write                 | A model of the system                                                                                | A model of the system                                            | The program, with contracts                                     |
| Notation                       | Close to Python                                                                                      | Mathematics: logic and sets. PlusCal looks more like code.       | Close to Rust, with contracts in a language for proofs          |
| Main question                  | Can any order of steps break a rule?                                                                 | Can any order of steps break a rule?                             | Does each function meet its contract?                           |
| How it answers                 | Visits every state                                                                                   | TLC visits every state                                           | You or an AI write proofs, and the compiler checks them         |
| When it fails                  | A run that breaks the rule. It is the shortest one, except for rules about what happens later.       | The same, if TLC uses one worker                                 | The goals that are not proved                                   |
| Rules about what happens later | Yes                                                                                                  | Yes                                                              | It can prove that code ends, but not liveness                   |
| Any number of actors           | `qedo induct`, for safety rules without pools or timers. You may have to add helper rules.           | TLAPS, with proofs you write                                     | Does not apply                                                  |
| Existing code                  | Log checks, generated tests and proofs of single methods                                             | Separate projects check logs or use AI agents to write the model | Ordinary Rust can be a start, with proofs of memory safety only |
| Runs in a browser              | Yes, for checks of up to 15 seconds                                                                  | Exploring only                                                   | No                                                              |
| Status                         | Version 0.0.1, may change                                                                            | Mature, run by a foundation                                      | Research preview, not maintained                                |

## Qedo and TLA+

Qedo takes its core idea from TLA+: describe states and steps, then check rules over every possible run. Here is the same model in both. A transfer moves 10 from Alice to Bob, and no money may be lost.

```qedo title="bank.qed"
model "Bank"

var alice: 0..30 = 30
var bob: 0..30 = 0

action transfer:
    when alice >= 10
    alice -= 10
    bob += 10

done when alice < 10

expect "money is conserved": always alice + bob == 30
```

```text title="Bank.tla"
---- MODULE Bank ----
EXTENDS Naturals
VARIABLES alice, bob

Init == alice = 30 /\ bob = 0

Transfer == /\ alice >= 10
            /\ alice' = alice - 10
            /\ bob' = bob + 10

Done == alice < 10 /\ UNCHANGED <<alice, bob>>

Next == Transfer \/ Done

Conserved == alice + bob = 30
====
```

TLC also needs a file that names what to check:

```text title="Bank.cfg"
INIT Init
NEXT Next
INVARIANT Conserved
```

Both checkers find 4 states and no error. In TLA+ a step is a formula that relates the old values to the new ones, so it also says what does not change. In Qedo a step is a list of changes, and everything else stays as it is.

**What Qedo adds**

- Results are written as numbered steps in plain words, and [Studio](generated/studio-guide.md) draws them.
- Channels that lose messages, crashes and timers are part of the language. In TLA+ you model them yourself. PlusCal has processes, like the actors in Qedo.
- `always possible` asks whether the system can still recover from every state. TLA+ has no direct way to say this.
- The [link to real code](generated/real-code.md) is part of the tool. It checks logs, writes tests and proves single methods. TLA+ has this in separate projects: [a published method](https://arxiv.org/abs/2404.16075) checks logs with TLC, and [Specular](https://github.com/specular-org/Specular) has AI agents write a TLA+ model of existing code and reproduce the bugs it finds.
- [`qedo export --tla`](generated/tla-export.md) writes a model for the tools of TLA+, so you can check a result with TLC or carry on there.

**What TLA+ does better**

- It has been used on real systems for many years. Qedo is new. Its checker is compared with TLC on the example models, on random ones and on 29 models ported from the [official TLA+ examples](https://github.com/tlaplus/Examples). On these 29, both checkers find the same number of states, and that every rule holds.
- Its mathematics is more general. Qedo keeps to values with limits, so that a check can finish.
- It has more tools. [Apalache](https://apalache-mc.org) checks with a solver instead of visiting each state, and [TLAPS](https://github.com/tlaplus/tlapm) checks proofs that you write.

## Qedo and Rattle

Rattle looks like Rust. You state what a function needs and what it promises, and the build fails until each promise is proved. The aim is a proof that reaches the bytes of the finished program.

The two find different mistakes:

- **Qedo works on the design.** Two transfers that are each correct can still lose money when their steps mix. Qedo looks for that mix before or after the code exists.
- **Rattle works on the code.** It can prove that a decompressor returns the right bytes for every input. Qedo is not made for that. Rattle's contracts can also describe threads and locks, but it does not search the runs of a design for you.

They come closest in [`qedo prove --lower`](generated/native-annotations.md#proofs-from-compiler-output), which proves that one method you already have does what one action of the model says. It is a much smaller promise than Rattle's:

|                      | `qedo prove --lower`                                                          | Rattle                             |
| -------------------- | ----------------------------------------------------------------------------- | ---------------------------------- |
| Code                 | Java, Kotlin, Go, Rust and TypeScript as they are                             | Rattle                             |
| Covers               | One method at a time                                                          | The whole program                  |
| Who writes the proof | A solver finds it, or gives an example that fails                             | You or an AI, helped by automation |
| Reaches              | What the compiler works with, such as JVM bytecode or typed TypeScript source | The x86 program                    |
| Rejects              | Code it cannot follow, such as loops of more than 32 turns                    | Code without a finished proof      |

Neither covers everything. Qedo trusts the solver, its own translation and the assumptions that it lists. Rattle trusts its proof checker, its translation from source code and its model of the processor and Linux. Its authors say that it has known holes and should not be used in production. It runs on x86-64 Linux only.

## Use them together

A model can find the mistake in a protocol, and a verified language can then prove the code that implements one part of it. Nothing connects Qedo and Rattle today.

## Sources

- TLA+: [the tools](https://github.com/tlaplus/tlaplus), [Web Explorer](https://docs.tlapl.us/using:tla_web_explorer), [Apalache features](https://apalache-mc.org/docs/apalache/features.html), [TLAPS](https://github.com/tlaplus/tlapm)
- Rattle: [README](https://github.com/anthropics/rattle), [guide](https://github.com/anthropics/rattle/blob/main/rattle/docs/GUIDE.md)
- Qedo: [Checking models](generated/checking.md), [Proofs for every size](generated/induction.md), [What a proof shows](generated/flow-format.md#what-a-proof-shows)
