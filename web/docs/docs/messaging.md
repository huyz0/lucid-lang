---
slug: /messaging
sidebar_label: Messages, faults and time
---

# Messages, faults and time

Kids in one kitchen look into the same jar. Computers can’t do that. They send each other messages, and a message can be slow, or get lost. This page explains how to say that in a model, and also how to say that a computer stops, and that time goes by.

New to words such as `actor` and `when`? See [Words in the examples](language/types.md#words). If you have never sent a message in a model, start with [Talking to each other](learn/talk.mdx).

## Channels {#channels}

A **channel** is a mailbox. Messages go in at one end and come out at the other.

```qedo
model "Letters to Grandma"

type Letter = Please(cookies: 1..2) | Thanks

channel post: Letter max 2

actor Ana:
    process:
        send Please(cookies: 2) on post
        then say_thanks
        send Thanks on post

actor Grandma:
    var to_bake: 0..2 = 0
    var thanked: bool = false

    on Please(cookies: n) from post:
        to_bake = n

    on Thanks from post:
        thanked = true

expect "Grandma gets both": eventually Grandma.to_bake == 2 and Grandma.thanked
```

- `type Letter` lists the letters that one can write. This is a [type with details](language/types.md#union): `Please` says how many cookies.
- `process` lists what Ana does, one step after another. `then` ends a step, and `say_thanks` is the name of the next one. [Processes](language/actors.md#processes) explains that.
- `channel post: Letter max 2` is the mailbox. Its name is `post`, only letters fit into it, and it has room for two.
- `send` puts a letter in.
- `on Please(cookies: n) from post:` says what Grandma does when such a letter comes. `n` is the number in it.

Sending is one step, and receiving is another one. Anything can happen in between. That is why messages are so good at causing trouble, and why it is worth checking them.

For simple messages, any small type will do: `channel post: 1..3 max 2` carries numbers.

### Room in the mailbox: `max` {#max}

`max 2` means that two messages can be on their way. If a third one is sent, that step has to wait until there is room.

Start with a small number. Each message on its way makes more states for Qedo to try. Most mistakes show up with two. With `max 1`, some of the [options](#channel-options) below can’t do anything.

### One mailbox for each copy: `per` {#per}

If there are several kids, each one needs a mailbox of its own. `channel box per Kid` makes them. `box[Kid[1]]` is the one of the first kid, and `box[me]` is my own. Here Mum picks a kid who gets a cookie, and then sends both to bed:

```qedo
model "One cookie, two kids"

type Note = Cookie | Bedtime

channel box per Kid: Note max 1

actor Mum:
    process:
        pick k from Kid
        send Cookie on box[k]
        then goodnight
        broadcast Bedtime on box

actor Kid count 2:
    var cookies: 0..1 = 0
    var asleep: bool = false

    on Cookie from box[me]:
        cookies = 1

    on Bedtime from box[me]:
        asleep = true

done when all k in Kid: k.asleep

expect "all go to sleep": eventually all k in Kid: k.asleep
```

`broadcast` puts one message into every mailbox, all in one step. It needs a channel with `per`. Like `send`, it waits until there is room, here in all of them.

## What can go wrong on the way {#channel-options}

Without an option, a channel is like a good pipe: nothing gets lost, and what goes in first comes out first. Real networks are not like that. Add what can happen to yours in parentheses, with commas between:

| Option           | What can happen                                                                                           |
| ---------------- | --------------------------------------------------------------------------------------------------------- |
| none, or `fifo`  | Nothing bad. The first one in is the first one out.                                                       |
| `reorder`        | Any message can come out next.                                                                            |
| `lossy`          | A message can get lost. But if somebody sends again and again, [something gets through](#lossy) some day. |
| `unfair loss`    | A message can get lost, even every time.                                                                  |
| `duplicate`      | A message can arrive two times, or more often.                                                            |
| `drop when full` | If the mailbox is full, a new message is thrown away, and the sender doesn’t wait.                        |

An option only says what **can** happen. No message has to get lost or arrive twice. Qedo still also tries the stories in which all goes well.

**Which ones do I need?** For messages over the internet, begin with `max 2 (lossy, reorder, duplicate)`. With `max 1`, there is no room for a second message, so `reorder` and `duplicate` do nothing. Many programs talk over a connection that keeps the order and repeats lost parts (its name is TCP). As long as it stays open, write no option. Other programs use a queue service, which keeps messages until somebody takes them. Look up what it promises: “at least once” means `duplicate`.

### In order: `fifo` {#fifo}

This is what you get if you write nothing. **Fifo** is short for “first in, first out”, like people who wait in a line.

```qedo
type Letter = One | Two

channel post: Letter max 2 (fifo)

actor Ana:
    process:
        send One on post
        then second
        send Two on post

actor Grandma:
    var last: 0..2 = 0
    on One from post:
        last = 1
    on Two from post:
        last = 2

expect "One comes first": never (Grandma receives Two then Grandma receives One)
```

The rule says: it never happens that `Two` is received, and `One` some time later. Here, `then` joins two [events](events.md#then). This rule holds. In the next example, it doesn’t.

### In any order: `reorder` {#reorder}

```qedo
type Letter = One | Two

channel post: Letter max 2 (reorder)

actor Ana:
    process:
        send One on post
        then second
        send Two on post

actor Grandma:
    var last: 0..2 = 0
    on One from post:
        last = 1
    on Two from post:
        last = 2

expect "One comes first": never (Grandma receives Two then Grandma receives One)
```

```text
✗ "One comes first" fails after 4 steps:
  0. initial state: Ana is at start, Grandma.last = 0, post = []
  1. Ana ran step start, sent One: Ana is at second, post = [One]
  2. Ana ran step second, sent Two: Ana is done, post = [One, Two]
  3. Grandma received Two: Grandma.last = 2, post = [One]
  4. Grandma received One: Grandma.last = 1, post = []
  the pattern is complete here
```

What helps: put a number into each message, and don’t let an old one overwrite a newer one.

### Lost: `lossy` {#lossy}

```qedo
type Letter = Please | Thanks

channel post: Letter max 1 (lossy)

actor Ana:
    process:
        send Please on post

actor Grandma:
    var asked: bool = false
    on Please from post:
        asked = true

expect "Grandma gets the letter": eventually Grandma.asked
```

```text
✗ "Grandma gets the letter" fails after 3 steps (a run that repeats forever):
  0. initial state: Ana is at start, Grandma.asked = false, post = []
  1. Ana ran step start, sent Please: Ana is done, post = [Please]
  2. lose a message from post: post = []
  3. nothing more happens (the run stays here) (back to step 2; repeats forever)
```

What helps: send it again, until you know that it arrived.

```qedo
type Letter = Please | Thanks

channel post: Letter max 1 (lossy)

actor Ana:
    action Ask:
        when not Grandma.asked
        send Please on post

actor Grandma:
    var asked: bool = false
    on Please from post:
        asked = true

done when Grandma.asked

expect "Grandma gets the letter": eventually Grandma.asked
```

Now the rule holds. A `lossy` channel promises something to each `on`: if it could take a letter again and again, it takes one some day. It doesn’t promise which one.

**Watch out:** in a channel that keeps the order, an `on` can only take the first letter. So with `max 2`, a letter that always waits behind another one can still get lost every time. With `reorder`, it doesn’t have to wait. In this small model, Ana can see what Grandma knows. In a real one, Grandma has to answer, and that answer can get lost too. [Talking to each other](learn/talk.mdx) shows how that goes.

### Lost every time: `unfair loss` {#unfair-loss}

With `unfair loss`, nobody promises that a message ever gets through. Use it if the line may be cut for good:

```qedo
type Letter = Please | Thanks

channel post: Letter max 1 (unfair loss)

actor Ana:
    action Ask:
        when not Grandma.asked
        send Please on post

actor Grandma:
    var asked: bool = false
    on Please from post:
        asked = true

done when Grandma.asked

expect "Grandma gets the letter": eventually Grandma.asked
```

```text
✗ "Grandma gets the letter" fails after 2 steps (a run that repeats forever):
  0. initial state: Grandma.asked = false, post = []
  1. Ana.Ask, sent Please: post = [Please]
  2. lose a message from post (back to step 0; repeats forever)
    Grandma.on Please could happen while this repeats, but only now and then, so nothing forces it
```

With this option, look at rules that say what never happens, and at `always possible`. Rules with `eventually` mostly fail.

### More than once: `duplicate` {#duplicate}

```qedo
type Letter = Pay | Thanks

channel post: Letter max 2 (duplicate)

actor Shop:
    process:
        send Pay on post

actor Ana:
    var paid: 0..3 = 0
    on Pay from post:
        paid = min(paid + 1, 3)

expect "Ana pays only once": always Ana.paid <= 1
```

```text
✗ "Ana pays only once" fails after 4 steps:
  0. initial state: Shop is at start, Ana.paid = 0, post = []
  1. Shop ran step start, sent Pay: Shop is done, post = [Pay]
  2. duplicate a message in post: post = [Pay, Pay]
  3. Ana received Pay: Ana.paid = 1, post = [Pay]
  4. Ana received Pay: Ana.paid = 2, post = []
```

What helps: remember which ones you have already dealt with. [Don’t charge twice](cases/charge-twice.mdx) shows how.

Qedo needs room in the channel for the second copy. With `max 1`, it can never put it there.

### Thrown away: `drop when full` {#drop-when-full}

```qedo
type Letter = Hello | Please

channel post: Letter max 1 (drop when full)

actor Ana:
    process:
        send Hello on post
        then ask
        send Please on post

actor Grandma:
    var asked: bool = false
    on Hello from post:
        asked = false
    on Please from post:
        asked = true

expect "Grandma gets the question": eventually Grandma.asked
```

```text
✗ "Grandma gets the question" fails after 4 steps (a run that repeats forever):
  0. initial state: Ana is at start, Grandma.asked = false, post = []
  1. Ana ran step start, sent Hello: Ana is at ask, post = [Hello]
  2. Ana ran step ask, sent Please: Ana is done
```

In step 2, the mailbox still holds `Hello`, so the question is gone. Ana doesn’t notice. Without the option, she would wait.

## Sending and receiving {#sending-and-receiving}

| I want to…                                       | Write                                  |
| ------------------------------------------------ | -------------------------------------- |
| [send a message](#send)                          | `send Please(cookies: 2) on post`      |
| [send one to a certain copy](#per)               | `send Cookie on box[Kid[1]]`           |
| [send one to every copy](#per)                   | `broadcast Bedtime on box`             |
| [do something when one arrives](#on)             | `on Please(cookies: n) from post:`     |
| [wait for one in a process](#receive)            | `receive Please(cookies: n) from post` |
| [throw away the ones that I don’t need](#ignore) | `ignore Hello`                         |
| [make a rule about what is on its way](#look)    | `always len(post) <= 1`                |

### Send: `send` {#send}

You can write `send` in an action, in a step of a process, and when another message arrives. The message is on its way when the step is over.

```qedo
type Letter = Please(cookies: 1..2) | Thanks

channel post: Letter max 1

actor Ana:
    var wrote: bool = false
    action Ask:
        when not wrote
        pick n from 1..2
        send Please(cookies: n) on post
        wrote = true

actor Grandma:
    on Please(cookies: n) from post:
        assert n > 0

done when Ana.wrote and post == []
```

**Watch out:** two `send`s in one step need room for both. In a mailbox with `max 1`, that never happens.

[`assert`](language/actions.md#assert) says what must be true when the letter arrives. Name every field of the message. A message without fields has no parentheses: `send Thanks on post`.

**Watch out:** if the channel is full, the whole step has to wait, not only the line with `send`. If both sides wait for room in the other’s mailbox, both are stuck. Qedo reports that as [a deadlock](properties.md#deadlock-and-termination).

### When a message arrives: `on` {#on}

`on` belongs to an actor. It is like an action that can happen whenever such a message can come out of the channel. It takes the message out.

```qedo
type Letter = Please(cookies: 1..2, from: Names) | Thanks

const Names = {ana, ben}

channel post: Letter max 2

actor Post:
    process:
        send Please(cookies: 1, from: ana) on post
        then second
        send Please(cookies: 2, from: ben) on post

actor Grandma:
    var baked: 0..3 = 0
    var likes: Names or none = none

    on Please(cookies: 1, from: _) from post:
        baked += 1

    on Please(cookies: 2, from: who) from post:
        when baked > 0
        baked += 2
        likes = who

expect "three cookies": eventually Grandma.baked == 3
```

What you write in the parentheses says which messages fit:

| In the parentheses | Which messages fit                                                                  |
| ------------------ | ----------------------------------------------------------------------------------- |
| `cookies: 1`       | only those with a 1                                                                 |
| `from: ana`        | only those from Ana, because `ana` is one of the `Names`                            |
| `from: who`        | all. `who` is not one of the names, so it is a new name for what is in the message. |
| `from: _`          | all. `_` says that you don’t need the value.                                        |

You can leave out fields that you don’t need: `on Please(cookies: 1) from post:`. You can start with a `when`, as in an action. As long as it is false, the message stays in the channel. If the channel keeps the order, the later ones wait behind it.

If several copies of an actor read the same channel, any one of them can get the message, but only one does. To let each copy get its own, use [`per`](#per).

### Wait for a message: `receive` {#receive}

In [a process](language/actors.md#processes), `receive` waits until a message comes. Use it if the actor does one thing after another, and `on` if it is ready for a message at any time.

```qedo
type Letter = Please(cookies: 1..2) | Yes | No

channel to_grandma: Letter max 1
channel to_ana: Letter max 1

actor Ana:
    var happy: bool = false

    process:
        send Please(cookies: 1) on to_grandma
        then wait
        receive answer from to_ana
        match answer:
            case Yes:
                happy = true
            case No:
                happy = false
            case _:
                fail "a strange letter"

actor Grandma:
    process:
        receive Please(cookies: n) from to_grandma
        pick kind from {true, false}
        if kind:
            send Yes on to_ana
        else:
            send No on to_ana

expect "Ana can get a yes": possible Ana.happy
```

- `receive Please(cookies: n) from to_grandma` waits for one kind of message.
- `receive answer from to_ana` takes any message and calls it `answer`. After that, [`match`](language/actions.md#match) looks at which one it is.
- `then wait` is important. A step happens as a whole or not at all. Without the `then`, Ana’s question would only go out together with the answer to it, so never.

**Watch out:** the promise of a [`lossy`](#lossy) channel is only for `on`. If a process waits for a message that is sent again and again, write [`process (strongly fair):`](properties.md#strongly-fair).

### Messages that nobody takes: `ignore` {#ignore}

In a channel that keeps the order, only the first message can come out. If nobody has an `on` or a `receive` for it, it blocks all the others:

```qedo
model "The first letter"

type Letter = Hello | Please

channel post: Letter max 1

actor Ana:
    process:
        send Hello on post
        then ask
        send Please on post

actor Grandma:
    var asked: bool = false
    on Please from post:
        asked = true

expect "Grandma gets the question": eventually Grandma.asked
```

```text
✗ "Grandma gets the question" fails after 2 steps (a run that repeats forever):
  0. initial state: Ana is at start, Grandma.asked = false, post = []
  1. Ana ran step start, sent Hello: Ana is at ask, post = [Hello]
  2. nothing more happens (the run stays here) (back to step 1; repeats forever)
```

Qedo also names the step that never happened:

```text
Never happened: Grandma.on Please.
```

`Hello` lies on top, and Grandma waits for `Please`. Nobody can do anything, so this is also a deadlock:

```text
✗ no deadlock fails after 1 step:
  0. initial state: Ana is at start, Grandma.asked = false, post = []
  1. Ana ran step start, sent Hello: Ana is at ask, post = [Hello]
  no step is possible here, and this is not a finished state
    Ana at ask waits to `send Please on post` (line 11), but post is full
    Grandma.on Please waits for `Please` (line 15), but the next one in post is `Hello`
```

If she should just throw it away, say so:

```qedo
model "The first letter"

type Letter = Hello | Please

channel post: Letter max 1

actor Ana:
    process:
        send Hello on post
        then ask
        send Please on post

actor Grandma:
    var asked: bool = false
    ignore Hello
    on Please from post:
        asked = true

expect "Grandma gets the question": eventually Grandma.asked
```

You can name several, with commas: `ignore Hello, Thanks`.

**Watch out:**

- `ignore` works only for channels that this actor reads with `on`, not with `receive`.
- Don’t name a message that also has an `on`. Then it could be thrown away before the `on` gets it.
- If all processes are done, a message that nobody takes is not reported as a deadlock. To find it, write a rule: `eventually always len(post) == 0`.

### Look into the mailbox {#look}

Rules, [monitors](events.md#monitors) and `done when` can look at the messages that are on their way. For them, a channel is [a list](language/types.md#list), and the next message to come out is the first one:

```qedo
model "On its way"

type Letter = Hello | Please

channel post: Letter max 2

actor Ana:
    process:
        send Hello on post
        then ask
        send Please on post

actor Grandma:
    on Hello from post:
        assert true
    on Please from post:
        assert true
```

| Rule                                                      | Result  | In words                                          |
| --------------------------------------------------------- | ------- | ------------------------------------------------- |
| `always len(post) <= 1`                                   | ✗ fails | both can be on their way at once                  |
| `possible Please in post`                                 | ✓ holds | the question is on its way at some moment         |
| `always (post == [] or post[0] != Please or Ana is done)` | ✓ holds | the question comes first only after both are sent |

`assert true` in the model does nothing. It is there because something has to stand below an `on`.

In a `reorder` channel, the messages have no order. There you can use `in`, `len`, `all`, `some`, `count` and `sum`, but not `post[0]` or `post == []`. Write `len(post) == 0`.

**Watch out:** a step can’t look into a channel. `when len(post) == 0` is an error, because a real sender can’t see it either. If a step needs to know, count in a variable.

For rules about a message that is sent or arrives, such as `Grandma receives Please`, see [events](events.md#message-events).

## When somebody stops: faults {#faults}

Computers break, programs are restarted, phones go into a tunnel. Write behind the name of the actor what can happen to it:

| Option                   | What can happen                                                                            |
| ------------------------ | ------------------------------------------------------------------------------------------ |
| `may crash`              | It stops at any moment between two steps, and does nothing more.                           |
| `restart resetting a, b` | After a crash, it can start again. It has forgotten `a` and `b`, and still knows the rest. |
| `may pause`              | It may stop taking steps for as long as it likes, but it forgets nothing.                  |

### A crash: `may crash` {#crash}

```qedo
model "Who has the spoon?"

var spoon: Kid or none = none

actor Kid count 2 (may crash):
    process:
        when spoon == none
        spoon = me
        then eat
        spoon = none

expect "the spoon comes back": always possible spoon == none
```

```text
✗ "the spoon comes back" fails after 2 steps:
  0. initial state: spoon = none, Kid[1] is at start, Kid[1] crashed = false, Kid[2] is at start, Kid[2] crashed = false
  1. Kid[1] ran step start: spoon = Kid[1], Kid[1] is at eat
  2. Kid[1] crashes: Kid[1] crashed = true
  from here, the condition can never become true again
```

One kid takes the spoon and falls asleep. Nobody can eat any more. Many real programs have this mistake with a lock.

There is another answer:

```text
✗ no deadlock fails after 2 steps:
  0. initial state: spoon = none, Kid[1] is at start, Kid[1] crashed = false, Kid[2] is at start, Kid[2] crashed = false
  1. Kid[1] crashes: Kid[1] crashed = true
  2. Kid[2] crashes: Kid[2] crashed = true
  no step is possible here, and this is not a finished state
    Kid[1] has crashed
    Kid[2] has crashed
```

Both kids crash, and then nothing can happen any more. If that is fine for you, say so with [`done when` or `deadlock off`](properties.md#deadlock-and-termination).

One step is never cut in half: a crash comes before it or after it.

### Start again: `restart resetting` {#restart}

A program that starts again has forgotten what was in its memory, but not what it wrote to the disk. After `resetting`, name what is forgotten:

```qedo
model "A counter that is saved"

actor Counter (may crash, restart resetting seen):
    var seen: 0..2 = 0
    var disk: 0..2 = 0

    action Count:
        when seen < 2
        seen += 1

    action Save:
        when disk != seen
        disk = seen

expect "nothing saved gets lost": always Counter.disk >= was Counter.disk
```

```text
✗ "nothing saved gets lost" fails after 5 steps:
  0. initial state: Counter.seen = 0, Counter.disk = 0, Counter crashed = false
  1. Counter.Count: Counter.seen = 1
  2. Counter.Save: Counter.disk = 1
  3. Counter crashes: Counter crashed = true
  4. Counter restarts: Counter.seen = 0, Counter crashed = false
  5. Counter.Save: Counter.disk = 0
```

`was Counter.disk` is the value [before the step](properties.md#was). After the restart, the counter begins with 0 and writes that over the 1 on the disk. It should look at the disk first:

```qedo
model "Look at the disk first"

actor Counter (may crash, restart resetting seen):
    var seen: 0..2 = 0
    var disk: 0..2 = 0

    process:
        seen = disk
        then count
        loop:
            when seen < 2
            seen += 1
            then save
            disk = seen

expect "nothing saved gets lost": always Counter.disk >= was Counter.disk
expect "it can always get done": always possible Counter.disk == 2
```

- After a restart, `seen` has its first value again, a process begins again at `start`, and [timers](#discrete-time) are off.
- `restart resetting` needs `may crash` beside it.

**Watch out:** Qedo never promises a restart, and a program may crash again and again. So `eventually` mostly fails with crashes. Use `always possible`, as here: whatever happened, it can still get done.

### Take a break: `may pause` {#pause}

`may pause` is for somebody who is slow, or away for a while. It means that all steps of this actor are [`(unfair)`](properties.md#fairness-what-liveness-assumes):

```qedo
model "Ben is slow"

var dishes: 0..2 = 2

actor Ben (may pause):
    action Wash:
        when dishes > 0
        dishes -= 1

done when dishes == 0

expect "they get clean": eventually dishes == 0
```

```text
✗ "they get clean" fails after 2 steps (a run that repeats forever):
  0. initial state: dishes = 2
  1. Ben.Wash: dishes = 1
  2. nothing more happens (the run stays here) (back to step 1; repeats forever)
    Ben.Wash could happen while this repeats, but Ben `may pause`, so nothing forces it
```

## Time and timers {#discrete-time}

Most models need no clock. Between two steps, any time can go by, and Qedo tries every order anyway. Use a timer when something happens **because** time is over: ask again if no answer came, or give up a lock.

A **timer** is an egg timer. You set it to a number, and it counts down to 0.

```qedo
model "Boil an egg"

actor Cook:
    timer egg: 0..3
    var ready: bool = false

    action Start:
        when egg == none and not ready
        start egg for 2

    action TakeOut:
        when egg expired
        ready = true
        egg = none

done when Cook.ready

expect "the egg gets ready": possible Cook.ready
```

```text
✓ "the egg gets ready" holds; it is reached in 4 steps:
  0. initial state: Cook.egg = none, Cook.ready = false
  1. Cook.Start: Cook.egg = 2
  2. time passes: Cook.egg = 1
  3. time passes: Cook.egg = 0
  4. Cook.TakeOut: Cook.egg = none, Cook.ready = true
```

| Timer             | What it means                                                                             |
| ----------------- | ----------------------------------------------------------------------------------------- |
| `timer egg: 0..3` | a timer that can be set to at most 3. It stands in an actor, and its range begins with 0. |
| `start egg for 2` | sets it to 2. If it is running already, it starts afresh.                                 |
| `egg == none`     | it is off. Every timer is off at the start.                                               |
| `egg expired`     | the time is over: it is at 0. It stays there until you start it again or turn it off.     |
| `egg = none`      | turns it off                                                                              |

`time passes` is a step that Qedo adds by itself. It makes all running timers one less, all at the same time.

What is 1? That is up to you: a second, a minute, a day. Only the order matters, so take the smallest numbers that show it. If one thing takes 30 seconds and another one 60, use 1 and 2.

**Watch out:** when the time is over, nothing has to happen at once. `TakeOut` can now happen, but other steps may come first, and time can go on for the other timers. In a real program it is the same: a computer can be busy when the clock rings.

## All of it in one model {#example}

Two clients ask a server for something. On the way to the server, messages get lost and change places. The server crashes, and each client asks again when its timer is over. Now and then a client also sends `Noise`, which the server throws away. The second rule says that, whatever happened, they can still finish.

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

## Next {#next}

You have seen nearly everything that can be in a model. What is missing are the settings of a check and the colours of a drawing. [Checking models](checking.md) is about what Qedo does with it.
