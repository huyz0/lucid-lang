# Qedo messages, faults and time

All of these are sugar: a channel is a bounded queue variable, and every option or fault only adds steps. The model at the end passes `qedo check`.

## Channels

```
type Msg = Request(from: Client, n: 0..2) | Reply(n: 0..2) | Ping
channel net: Msg max 2                       # one bounded FIFO queue
channel inbox per Client: Msg max 1          # one queue per copy: inbox[c], inbox[me]
channel net2: Msg max 2 (lossy, reorder)     # options, comma-separated
```

| Option | Adds |
| --- | --- |
| (none) / `fifo` | only the head message can be delivered |
| `reorder` | any message can be delivered |
| `lossy` | a step that deletes any message ("lose a message from net"). Fair loss: an `on` that can take a message again and again eventually takes one. For `receive`, write `process (strongly fair)` |
| `unfair loss` | lossy without fair loss (every message may be lost forever) |
| `duplicate` | a step that copies any message |
| `drop when full` | `send` on a full channel drops the message instead of waiting |

`sync` (rendezvous) is not supported by the checker yet.

## Sending and receiving

| Form | Where | Meaning |
| --- | --- | --- |
| `send Ping on net`, `send Reply(n: k) on inbox[c]` | any step | append; the step waits while the channel is full |
| `broadcast Ping on inbox` | any step | one copy into every queue of a `per` channel, in one step |
| `on Request(from: c, n: k) from net:` | actor | a handler: a step that takes a matching deliverable message and binds its fields |
| `on Ping from inbox[me]:` | actor | per-copy queue; a variant without fields has no `()` |
| `receive Reply(n: k) from inbox[me]` | process | a step that waits for a matching message |
| `receive m from inbox[me]` then `match m:` | process | take any message, then branch on it |
| `ignore Ping, Other` | actor | may drop these messages when they can be delivered, also if a handler takes them; only for channels that this actor reads with `on`, not with `receive` |

Use `_` for a field you do not care about: `on Data(n: _) from net:`. A handler may start with `when` guards like an action. Steps cannot read a channel (`when len(net) == 0` is an error); keep a counter variable if a step needs one.

Rules (`expect`, `def`, `done when`) and monitors can read a channel as the list of its waiting messages, the next one first: `always len(net) <= 1`, `never Ping in inbox[c]`, `net == [] or net[0] == Ping`. On a `reorder` channel only `in`, `len`, `all`, `some`, `count`, `sum` and set comprehensions work, since the messages have no order.

Unmatched head message on a FIFO channel: nothing can take it, so the channel is stuck. That shows up as a deadlock or a liveness failure. Add a handler, `ignore`, or `reorder`. (`defer` is not supported yet.)

Events for patterns and monitors: `Client[1] sends Request`, `Server receives Request(from: c)`, `Client[c] receives Reply`.

## Faults

`actor Server count 3 (may crash, restart resetting log, votes):`

- `may crash`: adds a step that crashes the copy; a crashed copy takes no steps and receives nothing.
- `restart resetting x, y`: adds a step that brings a crashed copy back with x, y at their initial values; other variables persist (like a disk). Needs `may crash`.
- Liveness rarely holds with crashes, because a copy may crash and never restart. Check recovery with `always possible P` instead.
- `may pause`: the copy may stop taking steps, so all its steps are unfair.
- Crashes, restarts and the loss or duplication of a message are never forced either: a run may stop where only they are possible.

## Discrete time

```
actor Node:
    timer retry: 0..3              # starts stopped: its value is none
    action Send:
        when retry == none or retry expired
        start retry for 2          # set to 2; running
```

A global "time passes" step lowers every running timer by one. `t expired` is true at 0. A timer's range needs a 0, because it counts down to it. Timers are state, so keep their ranges small. `urgent` is not supported yet.

## Example

```qedo
model "Retrying clients"

type Msg = Request(from: Client, n: 0..2) | Reply(n: 0..2) | Noise

channel to_server: Msg max 2 (lossy, reorder)
channel to_client per Client: Msg max 1

actor Client count 2:
    var got: 0..2 = 0
    timer retry: 0..2                    # starts stopped: none
    action Send:
        when got < 2 and (retry == none or retry expired)
        send Request(from: me, n: got) on to_server
        start retry for 2                # "time passes" counts it down
    action Chatter (unfair):
        when got == 0
        send Noise on to_server
    on Reply(n: k) from to_client[me]:
        if k == got:
            got += 1

actor Server (may crash, restart resetting handled):
    var handled: 0..3 = 0
    ignore Noise                         # drop Noise instead of getting stuck
    on Request(from: c, n: k) from to_server:
        handled = min(handled + 1, 3)
        send Reply(n: k) on to_client[c]

done when all c in Client: c.got == 2
expect "clients can finish": possible (all c in Client: c.got == 2)
# `eventually` would fail: the server may crash and never start again.
expect "clients can always still finish": always possible (all c in Client: c.got == 2)
expect "a restart forgets": possible (Server.handled == 0 and (some c in Client: c.got > 0))
```
