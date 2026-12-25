---
slug: /cases
sidebar_label: Which problem do you have?
---

# Which problem do you have?

Some mistakes happen again and again, in every kind of program. Here you find them by what you see.

| What you see                                                                               | What it often is                                  | Look here                                                                                                                      |
| ------------------------------------------------------------------------------------------ | ------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| The list doesn’t fit the word in the search box.                                           | A slow answer came after a newer one.             | [Don’t show an old answer](old-answer.mdx)                                                                                     |
| I saved, and my colleague’s change is gone.                                                | Both opened the page before one of them saved.    | [Don’t lose a change](same-page.mdx)                                                                                           |
| A message is missing until I load the page again.                                          | It came while the page was loading.               | [Don’t miss a message](missed-message.mdx)                                                                                     |
| Everything stands still, and everybody waits.                                              | Two of them wait for each other.                  | [Don’t get stuck](stuck.mdx)                                                                                                   |
| On a busy day, every request waits for a connection.                                       | Each holds one and wants a second.                | [Don’t run out of connections](no-connections.mdx)                                                                             |
| A team has no admin any more.                                                              | Two left at the same moment.                      | [Keep the last admin](nobody-left.mdx)                                                                                         |
| An order is in the table, but nobody worked on it.                                         | Its row showed up after a later one.              | [Don’t miss a row](missed-row.mdx)                                                                                             |
| I saved, and I still see the old one.                                                      | The page read a copy that is behind.              | [Find what you just saved](just-saved.mdx)                                                                                     |
| A customer paid twice.                                                                     | A request arrived again.                          | [Don’t charge twice](charge-twice.mdx)                                                                                         |
| An old price comes back and stays.                                                         | A slow request filled the cache.                  | [Don’t show an old price](old-price.mdx)                                                                                       |
| An email was never sent, or a bonus was given two times.                                   | A worker stopped halfway.                         | [Don’t lose a job](lost-job.mdx)                                                                                               |
| After an update, some changes are gone.                                                    | Old and new servers ran side by side.             | [Change a database while it runs](new-column.mdx)                                                                              |
| Two people paid for the last seat.                                                         | The time to pay ran out while one was paying.     | [Don’t sell a seat twice](last-seat.mdx)                                                                                       |
| An order was cancelled, and it came anyway.                                                | The cancel arrived before the order.              | [Cancel an order that isn’t there yet](cancel-first.mdx)                                                                       |
| An old result comes back over a newer one. Two servers both think that they are in charge. | A lock ran out while its owner was slow.          | [Only one in charge](one-in-charge.mdx)                                                                                        |
| During each update, a few people see an error.                                             | The old server stopped too early.                 | [Restart without losing requests](restart.mdx)                                                                                 |
| A counter is wrong.                                                                        | Two looked at the same time, and then both wrote. | [Find a race in your code](../workflows/find-a-race.mdx)                                                                       |
| An order was cancelled, but the money was not paid back.                                   | A job of several steps stopped halfway.           | The pattern [`saga`](../generated/patterns.md), with the example [Order](../generated/pattern-examples.md#order)               |
| Somebody still sees a page that they may not see.                                          | A right was taken away while it was in use.       | The pattern [`permission`](../generated/patterns.md), with the example [Documents](../generated/pattern-examples.md#documents) |

## How each case works

Each case starts with a story, and then goes the same way:

1. **A small model with the mistake in it.** Press **Open in Studio** below it to try it in your browser.
2. **What Qedo says:** a short story that goes wrong.
3. **The fix,** often after a first try that isn’t good enough yet.
4. **In your code:** what people really write, and what they forget.
5. **Check your code:** how Qedo can look at your program too, how you can see the mistake there yourself, or why the model is enough.

You need to know what a model is, and what `then` and a channel do. If you don’t yet, begin with [Your first file](../learn/first-file.mdx) and the lessons after it, up to [Talking to each other](../learn/talk.mdx). Each case explains the new words that it uses. [The language on one page](../language.md) leads to all the others.

## Your problem isn’t here?

Then make a model of it yourself:

1. Write down what went wrong, as a story in steps. “First … then … and suddenly …”
2. Ask who takes these steps. They become [actors](../learn/many.mdx).
3. Ask what they share. It becomes a [variable](../learn/remember.mdx) or a [channel](../learn/talk.mdx).
4. Ask what must never happen, and what must still be possible. These are your [rules](../learn/true.mdx).
5. Put a `then` wherever somebody else can come in between, and add `may crash` if a computer can stop.

Does Qedo find your story? Then the model is good, and you can try your fix on it. If it doesn’t, something is still missing: often a `then`, or a crash.

An AI assistant can write the first model for you. [Use Qedo with AI](../ai.md) shows how.
